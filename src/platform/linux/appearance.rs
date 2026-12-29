use std::sync::{
    atomic::{AtomicU8, Ordering},
    Once,
};
use std::time::Duration;

use futures_util::StreamExt;
use zbus::zvariant::Value;

use crate::terminal_theme::HostAppearance;

const NAMESPACE: &str = "org.freedesktop.appearance";
const KEY: &str = "color-scheme";
/// Wait between portal attempts, for sessions where it starts late or restarts.
const RETRY: Duration = Duration::from_secs(30);
const UNKNOWN: u8 = 0;
const DARK: u8 = 1;
const LIGHT: u8 = 2;

static APPEARANCE: AtomicU8 = AtomicU8::new(UNKNOWN);
static WATCHER: Once = Once::new();

/// Returns the last XDG portal color scheme. D-Bus work runs on a watcher thread so
/// the client loop only reads an atomic; `None` means no portal or no preference.
pub(crate) fn read_system_appearance() -> Option<HostAppearance> {
    WATCHER.call_once(|| {
        if let Err(err) = std::thread::Builder::new()
            .name("herdr-appearance".into())
            .spawn(watch)
        {
            tracing::debug!(err = %err, "system appearance watcher unavailable");
        }
    });
    match APPEARANCE.load(Ordering::Acquire) {
        DARK => Some(HostAppearance::Dark),
        LIGHT => Some(HostAppearance::Light),
        _ => None,
    }
}

fn watch() {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(err) => {
            tracing::debug!(err = %err, "system appearance runtime unavailable");
            return;
        }
    };
    loop {
        if let Err(err) = runtime.block_on(watch_portal()) {
            tracing::debug!(err = %err, "system appearance portal unavailable");
        }
        APPEARANCE.store(UNKNOWN, Ordering::Release);
        std::thread::sleep(RETRY);
    }
}

async fn watch_portal() -> zbus::Result<()> {
    let connection = zbus::Connection::session().await?;
    let settings = zbus::Proxy::new(
        &connection,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings",
    )
    .await?;
    // Subscribe before the first read so a change in between is not lost.
    let mut changes = settings.receive_signal("SettingChanged").await?;
    // ReadOne needs portal v2; older portals only have Read, which nests the variant.
    let initial: zbus::zvariant::OwnedValue =
        match settings.call("ReadOne", &(NAMESPACE, KEY)).await {
            Ok(value) => value,
            Err(_) => settings.call("Read", &(NAMESPACE, KEY)).await?,
        };
    store(&initial);
    while let Some(signal) = changes.next().await {
        let body = signal.body();
        let (namespace, key, value): (&str, &str, Value<'_>) = body.deserialize()?;
        if namespace == NAMESPACE && key == KEY {
            store(&value);
        }
    }
    Ok(())
}

fn store(value: &Value<'_>) {
    APPEARANCE.store(color_scheme(value), Ordering::Release);
}

/// Portal values: 0 = no preference, 1 = prefer dark, 2 = prefer light.
fn color_scheme(value: &Value<'_>) -> u8 {
    match value {
        Value::Value(inner) => color_scheme(inner),
        Value::U32(1) => DARK,
        Value::U32(2) => LIGHT,
        _ => UNKNOWN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_scheme_reads_direct_and_nested_portal_values() {
        assert_eq!(color_scheme(&Value::U32(1)), DARK);
        assert_eq!(color_scheme(&Value::U32(2)), LIGHT);
        assert_eq!(color_scheme(&Value::U32(0)), UNKNOWN);
        assert_eq!(
            color_scheme(&Value::Value(Box::new(Value::Value(Box::new(Value::U32(
                2
            )))))),
            LIGHT
        );
        assert_eq!(color_scheme(&Value::from("dark")), UNKNOWN);
    }
}
