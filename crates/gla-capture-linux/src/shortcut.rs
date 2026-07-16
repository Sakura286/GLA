use ashpd::desktop::{
    Session,
    global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut},
};
use futures_util::StreamExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutFallback {
    InterfaceUnavailable,
    RegistrationFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutMode {
    GlobalPortal,
    ApplicationButton(ShortcutFallback),
}

pub fn shortcut_mode_for_portal_version(version: Option<u32>) -> ShortcutMode {
    if version.is_some_and(|version| version >= 1) {
        ShortcutMode::GlobalPortal
    } else {
        ShortcutMode::ApplicationButton(ShortcutFallback::InterfaceUnavailable)
    }
}

pub enum ShortcutRegistration {
    Global(GlobalShortcutRegistration),
    ApplicationButton(ShortcutFallback),
}

impl ShortcutRegistration {
    pub fn mode(&self) -> ShortcutMode {
        match self {
            Self::Global(_) => ShortcutMode::GlobalPortal,
            Self::ApplicationButton(reason) => ShortcutMode::ApplicationButton(*reason),
        }
    }
}

pub struct GlobalShortcutRegistration {
    proxy: GlobalShortcuts,
    session: Session<GlobalShortcuts>,
    shortcut_id: String,
    trigger_description: String,
}

impl GlobalShortcutRegistration {
    pub fn trigger_description(&self) -> &str {
        &self.trigger_description
    }

    pub async fn next_activation(&self) -> Result<(), ashpd::Error> {
        let mut activations = self.proxy.receive_activated().await?;
        while let Some(activation) = activations.next().await {
            if activation.shortcut_id() == self.shortcut_id {
                return Ok(());
            }
        }
        Err(ashpd::Error::NoResponse)
    }

    pub async fn close(&self) -> Result<(), ashpd::Error> {
        self.session.close().await
    }
}

pub async fn register_manual_recognize_shortcut(
    preferred_trigger: Option<&str>,
) -> ShortcutRegistration {
    let proxy = match GlobalShortcuts::new().await {
        Ok(proxy)
            if shortcut_mode_for_portal_version(Some(proxy.version()))
                == ShortcutMode::GlobalPortal =>
        {
            proxy
        }
        Ok(_) | Err(_) => {
            return ShortcutRegistration::ApplicationButton(ShortcutFallback::InterfaceUnavailable);
        }
    };
    match register_with_proxy(proxy, preferred_trigger).await {
        Ok(registration) => ShortcutRegistration::Global(registration),
        Err(_) => ShortcutRegistration::ApplicationButton(ShortcutFallback::RegistrationFailed),
    }
}

pub async fn try_register_manual_recognize_shortcut(
    preferred_trigger: Option<&str>,
) -> Result<GlobalShortcutRegistration, ashpd::Error> {
    let proxy = GlobalShortcuts::new().await?;
    register_with_proxy(proxy, preferred_trigger).await
}

async fn register_with_proxy(
    proxy: GlobalShortcuts,
    preferred_trigger: Option<&str>,
) -> Result<GlobalShortcutRegistration, ashpd::Error> {
    let session = proxy.create_session(Default::default()).await?;
    let shortcut_id = "manual-recognize".to_owned();
    let shortcut =
        NewShortcut::new(&shortcut_id, "手动重新识别").preferred_trigger(preferred_trigger);
    let bound = proxy
        .bind_shortcuts(&session, &[shortcut], None, BindShortcutsOptions::default())
        .await;
    let request = match bound {
        Ok(request) => request,
        Err(error) => {
            let _ = session.close().await;
            return Err(error);
        }
    };
    let response = match request.response() {
        Ok(response) => response,
        Err(error) => {
            let _ = session.close().await;
            return Err(error);
        }
    };
    let trigger_description = response
        .shortcuts()
        .iter()
        .find(|shortcut| shortcut.id() == shortcut_id)
        .map(|shortcut| shortcut.trigger_description().to_owned())
        .unwrap_or_default();
    Ok(GlobalShortcutRegistration {
        proxy,
        session,
        shortcut_id,
        trigger_description,
    })
}

#[cfg(test)]
mod tests {
    use super::{ShortcutFallback, ShortcutMode, shortcut_mode_for_portal_version};

    #[test]
    fn missing_or_zero_version_falls_back_to_application_button() {
        assert_eq!(
            shortcut_mode_for_portal_version(None),
            ShortcutMode::ApplicationButton(ShortcutFallback::InterfaceUnavailable)
        );
        assert_eq!(
            shortcut_mode_for_portal_version(Some(0)),
            ShortcutMode::ApplicationButton(ShortcutFallback::InterfaceUnavailable)
        );
        assert_eq!(
            shortcut_mode_for_portal_version(Some(1)),
            ShortcutMode::GlobalPortal
        );
    }
}
