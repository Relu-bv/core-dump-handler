//! Identify the container a crashing process ran in from its cgroup. Unlike
//! the hostname (%h), the container's cgroup is created by the container
//! runtime. A process that can write to its cgroup tree can only add cgroups
//! below it, so the match closest to the root is the runtime's.

use std::fs;

/// Reads `<proc_path>/<pid>/cgroup` and returns the container ID in it.
/// `pid` must be a PID in the composer's PID namespace (the kernel's %P).
pub fn read_container_id(proc_path: &str, pid: &str) -> Option<String> {
    if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let contents = fs::read_to_string(format!("{proc_path}/{pid}/cgroup")).ok()?;
    container_id_from_cgroup(&contents)
}

/// Returns the container ID named by a /proc/<pid>/cgroup file, if any.
/// Runtimes name the container's cgroup after its 64-character hex ID, as
/// `cri-containerd-<id>.scope` (systemd cgroup driver) or `<id>` (cgroupfs).
pub fn container_id_from_cgroup(contents: &str) -> Option<String> {
    contents.lines().find_map(|line| {
        // Each line is "hierarchy-ID:controllers:path".
        let path = line.splitn(3, ':').nth(2)?;
        path.split('/').find_map(id_from_segment)
    })
}

fn id_from_segment(segment: &str) -> Option<String> {
    let name = segment.strip_suffix(".scope").unwrap_or(segment);
    let id = name.rsplit('-').next()?;
    let is_id = id.len() == 64 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    is_id.then(|| id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Path formats seen on real nodes (with random IDs): an EKS node with the
    // systemd cgroup driver and containerd, a Docker host, and host processes
    // outside any container.
    const EKS_ID: &str = "edac5dfd3c32ac1c3b8160b112289846c2e75edc7f45d1f6cfc9d0bea8e62f84";
    const EKS: &str = "0::/kubepods.slice/kubepods-besteffort.slice/kubepods-besteffort-pod786fbb8f_3819_46a3_9f09_951843bac632.slice/cri-containerd-edac5dfd3c32ac1c3b8160b112289846c2e75edc7f45d1f6cfc9d0bea8e62f84.scope\n";
    const DOCKER_ID: &str = "625916c0b0d20b1efeef3482e98c0403fe249e932a0d02cc37c6b4c94e95b09c";
    const DOCKER: &str =
        "0::/docker/625916c0b0d20b1efeef3482e98c0403fe249e932a0d02cc37c6b4c94e95b09c\n";

    #[test]
    fn finds_the_container_id() {
        assert_eq!(container_id_from_cgroup(EKS).as_deref(), Some(EKS_ID));
        assert_eq!(container_id_from_cgroup(DOCKER).as_deref(), Some(DOCKER_ID));
    }

    #[test]
    fn nested_cgroups_cannot_override_the_runtime_id() {
        // Constructed from the EKS path: a cgroup the container created below
        // its own, named like another container.
        let nested = format!("{}/{}\n", EKS.trim_end(), "f".repeat(64));
        assert_eq!(container_id_from_cgroup(&nested).as_deref(), Some(EKS_ID));
    }

    #[test]
    fn host_processes_have_no_container_id() {
        for contents in ["0::/init.scope\n", "0::/.lxc\n", "0::/\n", ""] {
            assert_eq!(container_id_from_cgroup(contents), None, "{contents:?}");
        }
    }

    #[test]
    fn reads_only_numeric_pids() {
        let dir = std::env::temp_dir().join(format!("cdc-cgroup-test-{}", std::process::id()));
        fs::create_dir_all(dir.join("42")).unwrap();
        fs::write(dir.join("42/cgroup"), EKS).unwrap();
        let proc_path = dir.to_str().unwrap();

        assert_eq!(read_container_id(proc_path, "42").as_deref(), Some(EKS_ID));
        assert_eq!(read_container_id(proc_path, "../42"), None);
        assert_eq!(read_container_id(proc_path, ""), None);
        assert_eq!(read_container_id(proc_path, "43"), None);
        fs::remove_dir_all(dir).unwrap();
    }
}
