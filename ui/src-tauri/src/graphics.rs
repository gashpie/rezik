//! A way around the graphics of WebKitGTK where they fail.
//!
//! With an NVIDIA card WebKitGTK cannot make its DMA-BUF buffers ("KMS: DRM_IOCTL_MODE_CREATE_DUMB
//! failed", "Failed to create GBM buffer") and the window stays empty. That was found on the laser
//! computer in milestone 2. There the renderer is switched off, unless the user has said otherwise.

use std::fs;
use std::path::Path;

const VARIABLE: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
const NVIDIA: &str = "0x10de";

/// The vendors of the display controllers (PCI class `0x03....`) in a folder like
/// `/sys/bus/pci/devices`.
fn display_vendors(devices: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(devices) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter(|entry| {
            fs::read_to_string(entry.path().join("class"))
                .is_ok_and(|class| class.trim().starts_with("0x03"))
        })
        .filter_map(|entry| fs::read_to_string(entry.path().join("vendor")).ok())
        .map(|vendor| vendor.trim().to_string())
        .collect()
}

/// The renderer is switched off when there is an NVIDIA display controller and the user has not set
/// the variable, whatever to.
fn dmabuf_must_be_off(user: Option<&str>, vendors: &[String]) -> bool {
    user.is_none() && vendors.iter().any(|vendor| vendor == NVIDIA)
}

/// Sets the variable if it is needed. It must run before any other thread starts.
pub fn apply() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let user = std::env::var(VARIABLE).ok();
    if dmabuf_must_be_off(
        user.as_deref(),
        &display_vendors(Path::new("/sys/bus/pci/devices")),
    ) {
        // SAFETY: it is the first thing the program does, so no other thread reads the environment.
        unsafe { std::env::set_var(VARIABLE, "1") };
        eprintln!("graphics: an NVIDIA card, so {VARIABLE}=1");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of PCI devices like the one in /sys, with (name, class, vendor).
    fn devices(name: &str, all: &[(&str, &str, &str)]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("vojeto-pci-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for (device, class, vendor) in all {
            let path = dir.join(device);
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join("class"), format!("{class}\n")).unwrap();
            fs::write(path.join("vendor"), format!("{vendor}\n")).unwrap();
        }
        dir
    }

    #[test]
    fn only_the_vendors_of_display_controllers_are_read() {
        let dir = devices(
            "read",
            &[
                ("0000:01:00.0", "0x030000", "0x10de"),
                ("0000:01:00.1", "0x040300", "0x10de"),
                ("0000:00:02.0", "0x038000", "0x8086"),
                ("0000:00:1f.0", "0x060100", "0x8086"),
            ],
        );

        let mut vendors = display_vendors(&dir);
        vendors.sort();

        assert_eq!(vendors, ["0x10de", "0x8086"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_folder_that_is_not_there_has_no_vendors() {
        assert!(display_vendors(Path::new("/nonexistent/pci")).is_empty());
    }

    #[test]
    fn the_renderer_is_switched_off_for_an_nvidia_card_and_not_for_others() {
        let nvidia = ["0x10de".to_string()];
        let amd = ["0x1002".to_string()];
        let both = ["0x8086".to_string(), "0x10de".to_string()];

        assert!(dmabuf_must_be_off(None, &nvidia));
        assert!(dmabuf_must_be_off(None, &both));
        assert!(!dmabuf_must_be_off(None, &amd));
        assert!(!dmabuf_must_be_off(None, &[]));
    }

    #[test]
    fn what_the_user_has_set_is_kept() {
        let nvidia = ["0x10de".to_string()];

        assert!(!dmabuf_must_be_off(Some("0"), &nvidia));
        assert!(!dmabuf_must_be_off(Some("1"), &nvidia));
    }
}
