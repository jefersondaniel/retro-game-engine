//! Ordered host-effect draining, independent of browser APIs.
//!
//! The runtime applies title/error/reset effects through the supplied callback.
//! Reset callbacks may append effects to this same queue; the cursor visits them
//! once, with a reset budget preventing recursive reset requests from spinning.

use engine_core::HostEffect;

const MAX_GRAPHICS_RESETS_PER_TICK: usize = 4;

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct EffectOutcome {
    pub(crate) quit: bool,
    pub(crate) requested_size: Option<(u32, u32)>,
}

pub(crate) fn drain_host_effects(
    effects: &mut Vec<HostEffect>,
    mut apply: impl FnMut(HostEffect, &mut Vec<HostEffect>) -> anyhow::Result<()>,
) -> anyhow::Result<EffectOutcome> {
    let result = (|| {
        let mut outcome = EffectOutcome::default();
        let mut cursor = 0;
        let mut resets = 0;
        let mut reset_limit_reported = false;
        while cursor < effects.len() {
            let effect = std::mem::replace(&mut effects[cursor], HostEffect::RequestQuit);
            cursor += 1;
            match effect {
                HostEffect::RequestQuit => outcome.quit = true,
                HostEffect::RequestOutputSize { width, height } => {
                    outcome.requested_size = Some((width, height));
                }
                HostEffect::RequestGraphicsReset if resets == MAX_GRAPHICS_RESETS_PER_TICK => {
                    if !reset_limit_reported {
                        reset_limit_reported = true;
                        apply(HostEffect::ReportError(format!(
                            "graphics reset limit ({MAX_GRAPHICS_RESETS_PER_TICK}) reached for this tick; further reset requests were ignored"
                        )), effects)?;
                    }
                }
                HostEffect::RequestGraphicsReset => {
                    resets += 1;
                    apply(effect, effects)?;
                }
                _ => apply(effect, effects)?,
            }
        }
        Ok(outcome)
    })();
    effects.clear();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_effect_reset_emissions_preserve_order_coalesce_size_and_do_not_replay() {
        let mut effects = vec![
            HostEffect::RequestOutputSize {
                width: 100,
                height: 100,
            },
            HostEffect::RequestGraphicsReset,
            HostEffect::SetWindowTitle("original".into()),
        ];
        let mut observed = Vec::new();
        let outcome = drain_host_effects(&mut effects, |effect, queue| {
            if effect == HostEffect::RequestGraphicsReset {
                queue.extend([
                    HostEffect::RequestOutputSize {
                        width: 200,
                        height: 150,
                    },
                    HostEffect::SetWindowTitle("reset".into()),
                    HostEffect::ReportError("reset error".into()),
                    HostEffect::RequestQuit,
                ]);
            }
            observed.push(effect);
            Ok(())
        })
        .unwrap();
        assert_eq!(
            outcome,
            EffectOutcome {
                quit: true,
                requested_size: Some((200, 150))
            }
        );
        assert_eq!(
            observed,
            vec![
                HostEffect::RequestGraphicsReset,
                HostEffect::SetWindowTitle("original".into()),
                HostEffect::SetWindowTitle("reset".into()),
                HostEffect::ReportError("reset error".into())
            ]
        );
        assert!(effects.is_empty());
        assert_eq!(
            drain_host_effects(&mut effects, |_, _| panic!("effect replayed")).unwrap(),
            EffectOutcome::default()
        );
    }

    #[test]
    fn host_effect_one_nested_reset_is_applied() {
        let mut effects = vec![HostEffect::RequestGraphicsReset];
        let mut resets = 0;
        drain_host_effects(&mut effects, |_, queue| {
            resets += 1;
            if resets == 1 {
                queue.push(HostEffect::RequestGraphicsReset);
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(resets, 2);
    }

    #[test]
    fn host_effect_reset_cap_reports_once_and_continues_other_effects() {
        let mut effects = vec![HostEffect::RequestGraphicsReset];
        let mut resets = 0;
        let mut diagnostics = 0;
        let mut titles = 0;
        let outcome = drain_host_effects(&mut effects, |effect, queue| {
            match effect {
                HostEffect::RequestGraphicsReset => {
                    resets += 1;
                    queue.extend([
                        HostEffect::RequestGraphicsReset,
                        HostEffect::RequestGraphicsReset,
                        HostEffect::SetWindowTitle("still processed".into()),
                        HostEffect::RequestQuit,
                    ]);
                }
                HostEffect::ReportError(message) => {
                    assert!(message.contains("limit (4)"));
                    diagnostics += 1;
                }
                HostEffect::SetWindowTitle(_) => titles += 1,
                _ => panic!("unexpected callback"),
            }
            Ok(())
        })
        .unwrap();
        assert_eq!((resets, diagnostics, titles), (4, 1, 4));
        assert!(outcome.quit);
        assert!(effects.is_empty());
    }

    #[test]
    fn host_effect_callback_failure_clears_consumed_queue() {
        let mut effects = vec![HostEffect::RequestGraphicsReset];
        let error =
            drain_host_effects(&mut effects, |_, _| anyhow::bail!("reset failed")).unwrap_err();
        assert_eq!(error.to_string(), "reset failed");
        assert!(effects.is_empty());
    }
}
