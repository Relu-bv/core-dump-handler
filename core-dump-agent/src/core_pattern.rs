//! The kernel.core_pattern that pipes core dumps to the composer.

/// The kernel keeps core_pattern in a 128-byte buffer (CORENAME_MAX_SIZE,
/// including the terminating NUL) and silently cuts off anything longer,
/// which would drop the composer's last arguments.
const MAX_LEN: usize = 127;

/// Builds the core_pattern for the composer at `composer`, writing cores to
/// `core_dir`, or fails if the kernel would truncate it.
pub fn core_pattern(composer: &str, core_dir: &str) -> Result<String, anyhow::Error> {
    let pattern =
        format!("|{composer} -c=%c -e=%e -p=%p -s=%s -t=%t -d={core_dir} -h=%h -E=%E -P=%P");
    if pattern.len() > MAX_LEN {
        anyhow::bail!(
            "kernel.core_pattern would be {} bytes, but the kernel keeps only {MAX_LEN}: {pattern}\n\
             Use a shorter host directory (HOST_DIR) or core directory (CORE_DIR).",
            pattern.len()
        );
    }
    Ok(pattern)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_directories_fit() {
        let pattern = core_pattern(
            "/var/mnt/core-dump-handler/cdc",
            "/var/mnt/core-dump-handler/cores",
        )
        .unwrap();
        assert_eq!(pattern.len(), 115);
        assert!(pattern.ends_with(" -P=%P"));
    }

    #[test]
    fn rejects_a_pattern_the_kernel_would_truncate() {
        // 53 bytes are fixed, so a 72-byte composer path and "/c" give 127.
        let longest = format!("/{}", "a".repeat(71));
        assert_eq!(core_pattern(&longest, "/c").unwrap().len(), MAX_LEN);
        assert!(core_pattern(&format!("{longest}a"), "/c").is_err());
    }
}
