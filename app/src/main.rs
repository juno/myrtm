use std::path::PathBuf;

fn resolve_data_dir(_arg: Option<String>, _env: Option<String>, _home: Option<String>) -> PathBuf {
    PathBuf::new()
}

fn main() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &str) -> Option<String> {
        Some(v.into())
    }

    #[test]
    fn data_dir_precedence() {
        assert_eq!(resolve_data_dir(s("/a"), s("/e"), s("/h")), PathBuf::from("/a"));
        assert_eq!(resolve_data_dir(None, s("/e"), s("/h")), PathBuf::from("/e"));
        assert_eq!(resolve_data_dir(None, None, s("/h")), PathBuf::from("/h/myrtm"));
    }
}
