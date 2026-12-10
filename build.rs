use embed_manifest::manifest::{ActiveCodePage, DpiAwareness, HeapType, Setting};
use embed_manifest::{embed_manifest, new_manifest};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=app.manifest");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let manifest = new_manifest("Win7Gad.WindowsSidebar.Native")
            .dpi_awareness(DpiAwareness::PerMonitorV2)
            .active_code_page(ActiveCodePage::Utf8)
            .heap_type(HeapType::SegmentHeap)
            .ui_access(false)
            .long_path_aware(Setting::Enabled);
        embed_manifest(manifest).expect("unable to embed Windows manifest");
    }
}
