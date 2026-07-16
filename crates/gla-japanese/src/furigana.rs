use gla_domain::FuriganaSegment;

use crate::{is_kanji, normalize_reading};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FuriganaAlignment {
    segments: Vec<FuriganaSegment>,
    uncertain: bool,
}

impl FuriganaAlignment {
    pub fn segments(&self) -> &[FuriganaSegment] {
        &self.segments
    }

    pub const fn uncertain(&self) -> bool {
        self.uncertain
    }
}

#[derive(Debug)]
struct SurfaceRun {
    surface: String,
    needs_ruby: bool,
}

pub fn align_furigana(surface: &str, reading: &str) -> FuriganaAlignment {
    let reading = normalize_reading(reading);
    let runs = surface_runs(surface);
    if runs.is_empty() {
        return FuriganaAlignment {
            segments: Vec::new(),
            uncertain: true,
        };
    }
    if runs.iter().all(|run| !run.needs_ruby) {
        let matches = normalize_reading(surface) == reading;
        return FuriganaAlignment {
            segments: vec![segment(surface, None)],
            uncertain: !matches,
        };
    }
    if runs.len() == 1 && runs[0].needs_ruby {
        return FuriganaAlignment {
            segments: vec![segment(surface, Some(&reading))],
            uncertain: surface.chars().count() > 1,
        };
    }

    let mut solutions = Vec::new();
    collect_solutions(
        &runs,
        &reading,
        0,
        0,
        vec![None; runs.len()],
        &mut solutions,
    );
    solutions.sort();
    solutions.dedup();
    if solutions.len() != 1 {
        return FuriganaAlignment {
            segments: vec![segment(surface, Some(&reading))],
            uncertain: true,
        };
    }

    let assignments = solutions.pop().expect("one solution was checked");
    let segments = runs
        .iter()
        .zip(assignments)
        .map(|(run, ruby)| segment(&run.surface, ruby.as_deref()))
        .collect();
    FuriganaAlignment {
        segments,
        uncertain: false,
    }
}

fn surface_runs(surface: &str) -> Vec<SurfaceRun> {
    let mut runs: Vec<SurfaceRun> = Vec::new();
    for character in surface.chars() {
        let needs_ruby = is_kanji(character);
        if let Some(last) = runs.last_mut().filter(|run| run.needs_ruby == needs_ruby) {
            last.surface.push(character);
        } else {
            runs.push(SurfaceRun {
                surface: character.to_string(),
                needs_ruby,
            });
        }
    }
    runs
}

fn collect_solutions(
    runs: &[SurfaceRun],
    reading: &str,
    run_index: usize,
    reading_position: usize,
    assignments: Vec<Option<String>>,
    solutions: &mut Vec<Vec<Option<String>>>,
) {
    if solutions.len() > 8 {
        return;
    }
    if run_index == runs.len() {
        if reading_position == reading.len() {
            solutions.push(assignments);
        }
        return;
    }
    let run = &runs[run_index];
    if !run.needs_ruby {
        let anchor = normalize_reading(&run.surface);
        if reading
            .get(reading_position..)
            .is_some_and(|remaining| remaining.starts_with(&anchor))
        {
            collect_solutions(
                runs,
                reading,
                run_index + 1,
                reading_position + anchor.len(),
                assignments,
                solutions,
            );
        }
        return;
    }

    if run_index + 1 == runs.len() {
        if reading_position < reading.len() {
            let mut completed = assignments;
            completed[run_index] = Some(reading[reading_position..].to_owned());
            collect_solutions(
                runs,
                reading,
                run_index + 1,
                reading.len(),
                completed,
                solutions,
            );
        }
        return;
    }

    let anchor = normalize_reading(&runs[run_index + 1].surface);
    for (relative, _) in reading[reading_position..].match_indices(&anchor) {
        let end = reading_position + relative;
        if end == reading_position {
            continue;
        }
        let mut candidate = assignments.clone();
        candidate[run_index] = Some(reading[reading_position..end].to_owned());
        collect_solutions(runs, reading, run_index + 1, end, candidate, solutions);
    }
}

fn segment(surface: &str, reading: Option<&str>) -> FuriganaSegment {
    FuriganaSegment::new(surface.to_owned(), reading.map(str::to_owned))
        .expect("surface runs are non-empty")
}
