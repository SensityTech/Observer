// On Windows the executable carries its icon, its version information, its manifest, which asks
// for no elevation, per-monitor DPI awareness, long paths and UTF-8, and the message the event log
// shows for the service's entries.
fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows_resources();
    }
}

#[cfg(windows)]
fn windows_resources() {
    const ICON: &str = "assets/observer.ico";
    const MANIFEST: &str = "assets/observer.manifest";
    for path in [ICON, MANIFEST] {
        println!("cargo::rerun-if-changed={path}");
    }
    let version = format!("{}.0", env!("CARGO_PKG_VERSION"));
    let messages =
        std::path::Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("messages.bin");
    if let Err(error) = std::fs::write(&messages, message_table()) {
        panic!("cannot write {}: {error}", messages.display());
    }
    let mut resources = winresource::WindowsResource::new();
    resources
        .set_icon_with_id(ICON, "1")
        .set_manifest_file(MANIFEST)
        .set("FileVersion", &version)
        .set("ProductVersion", &version)
        .set("ProductName", "Observer")
        .set("FileDescription", "Observer, a server manager for FiveM and RedM")
        .set("OriginalFilename", "observer.exe")
        .set("InternalName", "observer")
        .append_rc_content(&format!(
            "1 MESSAGETABLE \"{}\"",
            messages.display().to_string().replace('\\', "/")
        ));
    if let Err(error) = resources.compile() {
        panic!("cannot embed the Windows resources (the Windows SDK's rc.exe): {error}");
    }
}

/// One message, number 1, which is its first insert: the event log shows the text Observer
/// reports as it is. The layout is `MESSAGE_RESOURCE_DATA`: one block of ids, then each entry's
/// length and flags (1, UTF-16) before its text, padded to four bytes.
#[cfg(windows)]
fn message_table() -> Vec<u8> {
    const ID: u32 = 1;
    const UNICODE: u16 = 1;
    let mut text: Vec<u8> = "%1\r\n\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
    while !text.len().is_multiple_of(4) {
        text.push(0);
    }
    let length = u16::try_from(text.len() + 4).expect("one short message");
    let mut table = Vec::new();
    for value in [1, ID, ID, 16] {
        table.extend_from_slice(&u32::to_le_bytes(value));
    }
    table.extend_from_slice(&length.to_le_bytes());
    table.extend_from_slice(&UNICODE.to_le_bytes());
    table.extend_from_slice(&text);
    table
}
