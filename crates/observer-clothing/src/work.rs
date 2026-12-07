//! Work on many files at once: each item handed to one of a few threads, the results back in the
//! items' order. A resource holds tens of thousands of files, each waiting on the disk alone.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Whether an entry of a folder is a folder, as `Path::is_dir` says, a link followed. The listing
/// already says it for anything but a link: a resource's tens of thousands of files cost no call
/// to the system each.
pub fn is_folder(entry: &std::fs::DirEntry) -> bool {
    match entry.file_type() {
        Ok(kind) if !kind.is_symlink() => kind.is_dir(),
        _ => entry.path().is_dir(),
    }
}

/// How many threads work on files: the machine's, at most eight.
pub fn threads() -> usize {
    std::thread::available_parallelism()
        .map_or(4, std::num::NonZero::get)
        .min(8)
}

/// `work` done on every item, on up to [`threads`] threads, the results in the items' order.
pub fn each<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<R>>> = Mutex::new((0..items.len()).map(|_| None).collect());
    std::thread::scope(|scope| {
        for _ in 0..threads().min(items.len()) {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(at) else {
                        break;
                    };
                    let result = work(item);
                    if let Ok(mut results) = results.lock() {
                        results[at] = Some(result);
                    }
                }
            });
        }
    });
    results
        .into_inner()
        .unwrap_or_default()
        .into_iter()
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_is_worked_on_once_and_comes_back_in_its_order() {
        let items: Vec<u32> = (0..1000).collect();
        let doubled = each(&items, |item| item * 2);
        assert_eq!(doubled, items.iter().map(|item| item * 2).collect::<Vec<_>>());
        assert_eq!(each(&[] as &[u32], |item| *item), Vec::<u32>::new());
    }

    #[test]
    fn an_entry_is_a_folder_as_its_path_says_through_a_link() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("stream")).unwrap();
        std::fs::write(root.path().join("jbib.ydd"), b"model").unwrap();
        #[cfg(unix)]
        let linked = std::os::unix::fs::symlink(root.path().join("stream"), root.path().join("link"));
        #[cfg(windows)]
        let linked = std::os::windows::fs::symlink_dir(root.path().join("stream"), root.path().join("link"));
        let mut seen: Vec<(String, bool)> = std::fs::read_dir(root.path())
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                assert_eq!(is_folder(&entry), entry.path().is_dir());
                (
                    entry.file_name().to_string_lossy().into_owned(),
                    is_folder(&entry),
                )
            })
            .collect();
        seen.sort();
        let mut expected = vec![("jbib.ydd".to_owned(), false), ("stream".to_owned(), true)];
        // Windows makes a link only in developer mode or for an administrator.
        if linked.is_ok() {
            expected.insert(1, ("link".to_owned(), true));
        }
        assert_eq!(seen, expected);
    }
}
