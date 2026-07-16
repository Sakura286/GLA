use std::{
    os::fd::OwnedFd,
    sync::{Arc, Mutex, mpsc},
    thread::{self, JoinHandle},
};

use gla_capture::{CapturedFrame, FrameFlow, FrameSequence, PixelFormat, PushError};
use pipewire::spa::param::video::VideoFormat;
use pipewire::{self as pw, properties::properties, spa};
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WorkerError {
    #[error("unsupported PipeWire pixel format")]
    UnsupportedPixelFormat,
    #[error("PipeWire buffer uses a negative stride")]
    NegativeStride,
    #[error("PipeWire buffer chunk is outside mapped memory")]
    InvalidChunk,
    #[error("PipeWire setup failed: {0}")]
    PipeWire(String),
    #[error("PipeWire worker terminated before startup completed")]
    StartupDisconnected,
    #[error("PipeWire worker thread panicked")]
    ThreadPanicked,
}

impl From<pw::Error> for WorkerError {
    fn from(error: pw::Error) -> Self {
        Self::PipeWire(error.to_string())
    }
}

pub(crate) struct PipeWireWorker {
    stop_sender: pw::channel::Sender<()>,
    join_handle: Option<JoinHandle<Result<(), WorkerError>>>,
}

impl PipeWireWorker {
    pub(crate) fn start(
        node_id: u32,
        remote_fd: OwnedFd,
        frames: FrameFlow,
    ) -> Result<Self, WorkerError> {
        let (stop_sender, stop_receiver) = pw::channel::channel();
        let (ready_sender, ready_receiver) = mpsc::sync_channel(1);
        let worker_frames = frames.clone();
        let join_handle = thread::Builder::new()
            .name("gla-pipewire-capture".to_owned())
            .spawn(move || {
                let result = run_pipewire(
                    node_id,
                    remote_fd,
                    worker_frames.clone(),
                    stop_receiver,
                    &ready_sender,
                );
                worker_frames.close();
                if let Err(error) = &result {
                    let _ = ready_sender.try_send(Err(error.clone()));
                }
                result
            })
            .map_err(|error| WorkerError::PipeWire(error.to_string()))?;

        match ready_receiver.recv() {
            Ok(Ok(())) => Ok(Self {
                stop_sender,
                join_handle: Some(join_handle),
            }),
            Ok(Err(error)) => {
                let _ = join_handle.join();
                Err(error)
            }
            Err(_) => {
                let _ = join_handle.join();
                Err(WorkerError::StartupDisconnected)
            }
        }
    }

    pub(crate) fn stop(&mut self) -> Result<bool, WorkerError> {
        let Some(join_handle) = self.join_handle.take() else {
            return Ok(false);
        };
        let _ = self.stop_sender.send(());
        join_handle
            .join()
            .map_err(|_| WorkerError::ThreadPanicked)??;
        Ok(true)
    }
}

impl Drop for PipeWireWorker {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[derive(Debug)]
struct StreamData {
    video_info: spa::param::video::VideoInfoRaw,
    pixel_format: Option<PixelFormat>,
    sequence: u64,
    frames: FrameFlow,
}

fn run_pipewire(
    node_id: u32,
    remote_fd: OwnedFd,
    frames: FrameFlow,
    stop_receiver: pw::channel::Receiver<()>,
    ready_sender: &mpsc::SyncSender<Result<(), WorkerError>>,
) -> Result<(), WorkerError> {
    let mainloop = pw::main_loop::MainLoopRc::new(None)?;
    let context = pw::context::ContextRc::new(&mainloop, None)?;
    let core = context.connect_fd_rc(remote_fd, None)?;
    let stream = pw::stream::StreamRc::new(
        core,
        "gla-window-capture",
        properties! {
            *pw::keys::MEDIA_TYPE => "Video",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            *pw::keys::MEDIA_ROLE => "Screen",
        },
    )?;

    let runtime_error = Arc::new(Mutex::new(None::<String>));
    let state_loop = mainloop.clone();
    let state_error = runtime_error.clone();
    let process_loop = mainloop.clone();
    let _listener = stream
        .add_local_listener_with_user_data(StreamData {
            video_info: Default::default(),
            pixel_format: None,
            sequence: 0,
            frames,
        })
        .state_changed(move |_, _, _, state| {
            if let pw::stream::StreamState::Error(error) = state {
                *state_error
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(error.to_owned());
                state_loop.quit();
            }
        })
        .param_changed(|_, data, id, param| {
            let Some(param) = param else { return };
            if id != spa::param::ParamType::Format.as_raw() {
                return;
            }
            if data.video_info.parse(param).is_ok() {
                data.pixel_format = pixel_format_from_spa(data.video_info.format()).ok();
            }
        })
        .process(move |stream, data| {
            let (Some(pixel_format), Some(mut buffer)) =
                (data.pixel_format, stream.dequeue_buffer())
            else {
                return;
            };
            let Some(plane) = buffer.datas_mut().first_mut() else {
                return;
            };
            let (offset, size, stride) = {
                let chunk = plane.chunk();
                (chunk.offset(), chunk.size(), chunk.stride())
            };
            let Some(mapped) = plane.data() else {
                return;
            };
            let width = data.video_info.size().width;
            let height = data.video_info.size().height;
            let minimum_stride = width as usize * pixel_format.bytes_per_pixel();
            let Ok((bytes, stride)) =
                copy_mapped_chunk(mapped, offset, size, stride, minimum_stride, height)
            else {
                return;
            };
            data.sequence = data.sequence.wrapping_add(1);
            let Ok(frame) = CapturedFrame::new(
                FrameSequence::new(data.sequence),
                width,
                height,
                stride,
                pixel_format,
                bytes,
            ) else {
                return;
            };
            if data.frames.push(frame) == Err(PushError::Closed) {
                process_loop.quit();
            }
        })
        .register()?;

    let stop_loop = mainloop.clone();
    let _stop_receiver = stop_receiver.attach(mainloop.loop_(), move |_| stop_loop.quit());
    let format_bytes = supported_video_format_bytes();
    let mut params = [spa::pod::Pod::from_bytes(&format_bytes)
        .expect("serialized PipeWire format parameters must form a Pod")];
    stream.connect(
        spa::utils::Direction::Input,
        Some(node_id),
        pw::stream::StreamFlags::AUTOCONNECT | pw::stream::StreamFlags::MAP_BUFFERS,
        &mut params,
    )?;
    ready_sender
        .send(Ok(()))
        .map_err(|_| WorkerError::StartupDisconnected)?;
    mainloop.run();

    if let Some(error) = runtime_error
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
    {
        Err(WorkerError::PipeWire(error))
    } else {
        Ok(())
    }
}

fn supported_video_format_bytes() -> Vec<u8> {
    let object = spa::pod::object!(
        spa::utils::SpaTypes::ObjectParamFormat,
        spa::param::ParamType::EnumFormat,
        spa::pod::property!(
            spa::param::format::FormatProperties::MediaType,
            Id,
            spa::param::format::MediaType::Video
        ),
        spa::pod::property!(
            spa::param::format::FormatProperties::MediaSubtype,
            Id,
            spa::param::format::MediaSubtype::Raw
        ),
        spa::pod::property!(
            spa::param::format::FormatProperties::VideoFormat,
            Choice,
            Enum,
            Id,
            VideoFormat::BGRx,
            VideoFormat::BGRx,
            VideoFormat::BGRA,
            VideoFormat::RGBx,
            VideoFormat::RGBA,
            VideoFormat::BGR,
            VideoFormat::RGB,
        ),
        spa::pod::property!(
            spa::param::format::FormatProperties::VideoSize,
            Choice,
            Range,
            Rectangle,
            spa::utils::Rectangle {
                width: 1280,
                height: 720
            },
            spa::utils::Rectangle {
                width: 1,
                height: 1
            },
            spa::utils::Rectangle {
                width: 8192,
                height: 8192
            }
        ),
        spa::pod::property!(
            spa::param::format::FormatProperties::VideoFramerate,
            Choice,
            Range,
            Fraction,
            spa::utils::Fraction { num: 15, denom: 1 },
            spa::utils::Fraction { num: 0, denom: 1 },
            spa::utils::Fraction { num: 60, denom: 1 }
        ),
    );
    spa::pod::serialize::PodSerializer::serialize(
        std::io::Cursor::new(Vec::new()),
        &spa::pod::Value::Object(object),
    )
    .expect("static PipeWire format parameters must serialize")
    .0
    .into_inner()
}

fn pixel_format_from_spa(format: VideoFormat) -> Result<PixelFormat, WorkerError> {
    if format == VideoFormat::BGRA {
        Ok(PixelFormat::Bgra8888)
    } else if format == VideoFormat::BGRx {
        Ok(PixelFormat::Bgrx8888)
    } else if format == VideoFormat::RGBA {
        Ok(PixelFormat::Rgba8888)
    } else if format == VideoFormat::RGBx {
        Ok(PixelFormat::Rgbx8888)
    } else if format == VideoFormat::BGR {
        Ok(PixelFormat::Bgr888)
    } else if format == VideoFormat::RGB {
        Ok(PixelFormat::Rgb888)
    } else {
        Err(WorkerError::UnsupportedPixelFormat)
    }
}

fn copy_mapped_chunk(
    mapped: &[u8],
    offset: u32,
    size: u32,
    stride: i32,
    minimum_stride: usize,
    height: u32,
) -> Result<(Vec<u8>, usize), WorkerError> {
    if stride < 0 {
        return Err(WorkerError::NegativeStride);
    }
    let stride = if stride == 0 {
        minimum_stride
    } else {
        stride as usize
    };
    if stride < minimum_stride {
        return Err(WorkerError::InvalidChunk);
    }
    let required = stride
        .checked_mul(height as usize)
        .ok_or(WorkerError::InvalidChunk)?;
    let offset = offset as usize;
    let chunk_size = size as usize;
    let chunk_end = offset
        .checked_add(chunk_size)
        .ok_or(WorkerError::InvalidChunk)?;
    let data_end = offset
        .checked_add(required)
        .ok_or(WorkerError::InvalidChunk)?;
    if required > chunk_size || chunk_end > mapped.len() || data_end > mapped.len() {
        return Err(WorkerError::InvalidChunk);
    }
    Ok((mapped[offset..data_end].to_vec(), stride))
}

#[cfg(test)]
mod tests {
    use gla_capture::PixelFormat;
    use pipewire::spa::param::video::VideoFormat;

    use super::{WorkerError, copy_mapped_chunk, pixel_format_from_spa};

    #[test]
    fn maps_only_supported_packed_rgb_formats() {
        assert_eq!(
            pixel_format_from_spa(VideoFormat::BGRA),
            Ok(PixelFormat::Bgra8888)
        );
        assert_eq!(
            pixel_format_from_spa(VideoFormat::BGRx),
            Ok(PixelFormat::Bgrx8888)
        );
        assert_eq!(
            pixel_format_from_spa(VideoFormat::RGBA),
            Ok(PixelFormat::Rgba8888)
        );
        assert_eq!(
            pixel_format_from_spa(VideoFormat::RGBx),
            Ok(PixelFormat::Rgbx8888)
        );
        assert_eq!(
            pixel_format_from_spa(VideoFormat::BGR),
            Ok(PixelFormat::Bgr888)
        );
        assert_eq!(
            pixel_format_from_spa(VideoFormat::RGB),
            Ok(PixelFormat::Rgb888)
        );
        assert_eq!(
            pixel_format_from_spa(VideoFormat::NV12),
            Err(WorkerError::UnsupportedPixelFormat)
        );
    }

    #[test]
    fn copies_only_the_valid_chunk_and_preserves_stride() {
        let mapped = [9, 9, 1, 2, 3, 4, 5, 6, 7, 8, 9];
        assert_eq!(
            copy_mapped_chunk(&mapped, 2, 8, 4, 4, 2),
            Ok((vec![1, 2, 3, 4, 5, 6, 7, 8], 4))
        );
        assert_eq!(
            copy_mapped_chunk(&mapped, 2, 8, -4, 4, 2),
            Err(WorkerError::NegativeStride)
        );
        assert_eq!(
            copy_mapped_chunk(&mapped, 8, 8, 4, 4, 2),
            Err(WorkerError::InvalidChunk)
        );
    }
}
