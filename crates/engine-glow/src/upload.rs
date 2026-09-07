//! Checked allocation/upload action boundaries.
//!
//! Preserve completed prefixes when a later GPU operation fails. Drawing and
//! ordinary cached state changes do not query driver errors through this helper.

pub(super) fn apply_checked_actions<T>(
    actions: &[T],
    mut apply: impl FnMut(&T) -> anyhow::Result<()>,
) -> (usize, anyhow::Result<()>) {
    for (index, action) in actions.iter().enumerate() {
        if let Err(error) = apply(action) {
            return (index, Err(error));
        }
    }
    (actions.len(), Ok(()))
}

pub(super) fn check_error(error: u32, operation: &str) -> anyhow::Result<()> {
    if error != 0 {
        anyhow::bail!("{operation} failed with GL error 0x{error:04x}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_failure_preserves_prefix_and_stops_later_actions() {
        for failed_index in 0..4 {
            let mut visited = Vec::new();
            let (applied, result) = apply_checked_actions(&[0, 1, 2, 3], |&action| {
                visited.push(action);
                check_error(if action == failed_index { 0x0505 } else { 0 }, "upload")
            });
            assert_eq!(applied, failed_index);
            assert_eq!(visited, (0..=failed_index).collect::<Vec<_>>());
            assert!(result.unwrap_err().to_string().contains("0x0505"));
        }
        let (applied, result) = apply_checked_actions(&[0, 1, 2, 3], |_| Ok(()));
        assert_eq!(applied, 4);
        assert!(result.is_ok());
    }
}
