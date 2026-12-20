use super::{atomic_bytes, Engine, Value};

use std::{fs, path::Path};
use windows::{
    core::HSTRING,
    Win32::{
        Foundation::CloseHandle,
        System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE},
    },
};

pub(super) fn ipc_limit() -> usize {
    128 * 1024
}

fn notify(dir: &Path) {
    let name = HSTRING::from(crate::card_event::event_name(dir));
    unsafe {
        if let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, &name) {
            let _ = SetEvent(event);
            let _ = CloseHandle(event);
        }
    }
}

pub(super) fn clear(dir: &Path) {
    for index in 0..32 {
        let _ = fs::remove_file(dir.join(format!("target-{index}.card")));
    }
}

pub(super) fn save(engine: &Engine, build: &Value, cmd: &Value) {
    let Some(index) = cmd["index"].as_u64().filter(|&i| i < 32) else {
        return;
    };
    let Some(variant) = engine.saved_variant else {
        return;
    };
    if cmd["targetCard"] != engine.revision
        || cmd["variant"] != variant
        || !build["variants"][variant]["gearAffixes"][index as usize].is_object()
        || !cmd["rows"].as_array().is_some_and(|r| r.len() <= 64)
    {
        return;
    }
    let bytes = serde_json::json!({
        "revision":engine.revision, "variant":variant, "index":index,
        "grade":cmd["grade"], "art":cmd["art"], "rows":cmd["rows"],
        "slot":build["variants"][variant]["gearAffixes"][index as usize]["slot"]
    })
    .to_string();
    if let Err(error) = atomic_bytes(
        &engine.session.join(format!("target-{index}.card")),
        bytes.as_bytes(),
    ) {
        eprintln!("target card cache: {error}");
    } else {
        notify(&engine.session);
    }
}
