//! Test-only semantic recorder for OpenGL-family submission plans.
//!
//! `SemanticRecorder` consumes existing pure Rust planner outputs — submission
//! commands, buffer upload actions, texture residency actions, draw commands,
//! and startup descriptors — and stores intent-level events for integration
//! tests. It is deliberately not a fake device: there are no backend handles, no
//! raw GL/WebGL call traits, no numeric GL constants, and no texture pixel
//! payloads in recorded events. Host crates remain responsible for translating
//! these semantics into platform API calls.

use crate::{
    shader_source, AppliedBufferActionPrefix, AppliedTextureActionPrefix, BufferAction,
    BufferUploadPlan, DrawCommand, DrawOrdinal, GlCapabilities, ResidentTextureKey, SamplerKey,
    ShaderContract, ShaderDialect, StateCommand, SubmissionCommand, SubmissionPath, SubmissionPlan,
    TextureAction, TextureActionPlan, TextureRevision, TextureSize, TextureUploadBytes,
    TextureUploadReason, TextureUseOrdinal, VertexLayout, STANDARD_SHADER_CONTRACT,
    STANDARD_VERTEX_LAYOUT,
};

#[derive(Debug, Default)]
pub(crate) struct SemanticRecorder {
    frames: Vec<RecordedFrame>,
}

impl SemanticRecorder {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn record_frame_application(
        &mut self,
        submission: &SubmissionPlan<'_>,
        textures: &TextureActionPlan<'_>,
        failure: Option<FailurePoint>,
    ) -> RecordedApplication {
        let mut frame = RecordedFrame::default();
        let mut texture_cursor = TextureCursor::new(textures.actions());

        let begin_states = leading_frame_setup_commands(submission.commands());
        for command in &submission.commands()[..begin_states] {
            if let SubmissionCommand::State(state) = command {
                frame.events.push(RecordedEvent::State(*state));
            }
        }

        let applied_buffers =
            match record_buffers(submission.buffer_upload_plan(), &mut frame, failure) {
                BufferRecordResult::Applied(prefix) => prefix,
                BufferRecordResult::Failed(prefix, failure) => {
                    self.frames.push(frame.clone());
                    return RecordedApplication {
                        frame,
                        applied_buffers: prefix,
                        applied_textures: AppliedTextureActionPrefix::none(),
                        failure: Some(failure),
                    };
                }
            };

        for command in &submission.commands()[begin_states..] {
            match command {
                SubmissionCommand::State(state) => frame.events.push(RecordedEvent::State(*state)),
                SubmissionCommand::Draw(draw) => {
                    if let Some(failure) = texture_cursor.record_until_ordinal(
                        TextureUseOrdinal::new(draw.draw_ordinal().get()),
                        &mut frame,
                        failure,
                    ) {
                        let applied_textures = textures.applied_prefix(texture_cursor.applied);
                        self.frames.push(frame.clone());
                        return RecordedApplication {
                            frame,
                            applied_buffers,
                            applied_textures,
                            failure: Some(failure),
                        };
                    }
                    if failure == Some(FailurePoint::BeforeDraw(draw.draw_ordinal())) {
                        let applied_textures = textures.applied_prefix(texture_cursor.applied);
                        self.frames.push(frame.clone());
                        return RecordedApplication {
                            frame,
                            applied_buffers,
                            applied_textures,
                            failure,
                        };
                    }
                    frame.events.push(RecordedEvent::Draw(*draw));
                }
            }
        }

        if let Some(failure) = texture_cursor.record_remaining(&mut frame, failure) {
            let applied_textures = textures.applied_prefix(texture_cursor.applied);
            self.frames.push(frame.clone());
            return RecordedApplication {
                frame,
                applied_buffers,
                applied_textures,
                failure: Some(failure),
            };
        }

        let applied_textures = textures.applied_prefix(texture_cursor.applied);
        self.frames.push(frame.clone());
        RecordedApplication {
            frame,
            applied_buffers,
            applied_textures,
            failure: None,
        }
    }

    pub(crate) fn record_texture_plan_application(
        &mut self,
        textures: &TextureActionPlan<'_>,
        failure: Option<FailurePoint>,
    ) -> RecordedApplication {
        let mut frame = RecordedFrame::default();
        let mut cursor = TextureCursor::new(textures.actions());
        let failure = cursor.record_remaining(&mut frame, failure);
        let applied_textures = textures.applied_prefix(cursor.applied);
        self.frames.push(frame.clone());
        RecordedApplication {
            frame,
            applied_buffers: AppliedBufferActionPrefix::none(),
            applied_textures,
            failure,
        }
    }

    pub(crate) fn last_frame(&self) -> Option<&RecordedFrame> {
        self.frames.last()
    }

    pub(crate) fn record_surface_unavailable_skip(&mut self) -> RecordedFrame {
        let frame = RecordedFrame::default();
        self.frames.push(frame.clone());
        frame
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RecordedApplication {
    pub(crate) frame: RecordedFrame,
    pub(crate) applied_buffers: AppliedBufferActionPrefix,
    pub(crate) applied_textures: AppliedTextureActionPrefix,
    pub(crate) failure: Option<FailurePoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FailurePoint {
    BeforeBufferAction(usize),
    BeforeTextureAction(usize),
    BeforeTextureOrdinal(TextureUseOrdinal),
    BeforeDraw(DrawOrdinal),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RecordedFrame {
    pub(crate) events: Vec<RecordedEvent>,
}

impl RecordedFrame {
    pub(crate) fn counts(&self) -> RecordedCounts {
        let mut counts = RecordedCounts::default();
        for event in &self.events {
            match event {
                RecordedEvent::State(_) => counts.state += 1,
                RecordedEvent::Buffer(action) => {
                    counts.buffer += 1;
                    if matches!(action, BufferAction::Grow { .. }) {
                        counts.buffer_grows += 1;
                    }
                }
                RecordedEvent::Texture(event) => {
                    counts.texture += 1;
                    match event {
                        RecordedTextureEvent::CreateUpload { upload_bytes, .. }
                        | RecordedTextureEvent::UploadExisting { upload_bytes, .. }
                        | RecordedTextureEvent::UploadRegions { upload_bytes, .. } => {
                            counts.texture_uploads += 1;
                            counts.uploaded_texture_bytes = TextureUploadBytes::new(
                                counts
                                    .uploaded_texture_bytes
                                    .get()
                                    .saturating_add(upload_bytes.get()),
                            );
                        }
                        RecordedTextureEvent::SetSampler { .. } => counts.sampler_updates += 1,
                        RecordedTextureEvent::DeleteResident { .. } => counts.texture_deletes += 1,
                        RecordedTextureEvent::ForgetResident { .. }
                        | RecordedTextureEvent::ForgetAll => {}
                    }
                }
                RecordedEvent::Draw(_) => counts.draw += 1,
            }
        }
        counts.total = self.events.len();
        counts
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct RecordedCounts {
    pub(crate) total: usize,
    pub(crate) state: usize,
    pub(crate) buffer: usize,
    pub(crate) buffer_grows: usize,
    pub(crate) texture: usize,
    pub(crate) texture_uploads: usize,
    pub(crate) uploaded_texture_bytes: TextureUploadBytes,
    pub(crate) sampler_updates: usize,
    pub(crate) texture_deletes: usize,
    pub(crate) draw: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum RecordedEvent {
    State(StateCommand),
    Buffer(BufferAction),
    Texture(RecordedTextureEvent),
    Draw(DrawCommand),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RecordedTextureEvent {
    CreateUpload {
        key: ResidentTextureKey,
        ordinal: TextureUseOrdinal,
        identity: crate::TextureIdentity,
        revision: TextureRevision,
        size: TextureSize,
        reason: TextureUploadReason,
        upload_bytes: TextureUploadBytes,
    },
    UploadExisting {
        key: ResidentTextureKey,
        ordinal: TextureUseOrdinal,
        identity: crate::TextureIdentity,
        revision: TextureRevision,
        size: TextureSize,
        reason: TextureUploadReason,
        upload_bytes: TextureUploadBytes,
    },
    UploadRegions {
        key: ResidentTextureKey,
        ordinal: TextureUseOrdinal,
        identity: crate::TextureIdentity,
        since: TextureRevision,
        revision: TextureRevision,
        upload_bytes: TextureUploadBytes,
    },
    SetSampler {
        key: ResidentTextureKey,
        sampler: SamplerKey,
        ordinal: TextureUseOrdinal,
    },
    DeleteResident {
        key: ResidentTextureKey,
    },
    ForgetResident {
        key: ResidentTextureKey,
    },
    ForgetAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RecordedStartup {
    pub(crate) path: SubmissionPath,
    pub(crate) shader_dialect: ShaderDialect,
    pub(crate) index_element: RecordedIndexElement,
    pub(crate) layout: VertexLayout,
    pub(crate) shader_contract: ShaderContract,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RecordedIndexElement {
    U16,
}

pub(crate) fn record_startup_contract(
    capabilities: GlCapabilities,
) -> anyhow::Result<RecordedStartup> {
    let validated = capabilities.validate()?;
    STANDARD_VERTEX_LAYOUT.validate_standard()?;
    let source = shader_source(validated.dialect, crate::ShaderVariant::default());
    Ok(RecordedStartup {
        path: validated.path,
        shader_dialect: source.dialect,
        index_element: RecordedIndexElement::U16,
        layout: STANDARD_VERTEX_LAYOUT,
        shader_contract: STANDARD_SHADER_CONTRACT,
    })
}

enum BufferRecordResult {
    Applied(AppliedBufferActionPrefix),
    Failed(AppliedBufferActionPrefix, FailurePoint),
}

fn record_buffers(
    plan: BufferUploadPlan<'_>,
    frame: &mut RecordedFrame,
    failure: Option<FailurePoint>,
) -> BufferRecordResult {
    for (index, action) in plan.actions().iter().enumerate() {
        if failure == Some(FailurePoint::BeforeBufferAction(index)) {
            return BufferRecordResult::Failed(plan.applied_prefix(index), failure.unwrap());
        }
        frame.events.push(RecordedEvent::Buffer(*action));
    }
    BufferRecordResult::Applied(plan.all_actions_applied())
}

struct TextureCursor<'a> {
    actions: &'a [TextureAction],
    index: usize,
    applied: usize,
}

impl<'a> TextureCursor<'a> {
    fn new(actions: &'a [TextureAction]) -> Self {
        Self {
            actions,
            index: 0,
            applied: 0,
        }
    }

    fn record_until_ordinal(
        &mut self,
        ordinal: TextureUseOrdinal,
        frame: &mut RecordedFrame,
        failure: Option<FailurePoint>,
    ) -> Option<FailurePoint> {
        while let Some(action) = self.actions.get(self.index) {
            let Some(action_ordinal) = action.ordinal() else {
                break;
            };
            if action_ordinal.get() > ordinal.get() {
                break;
            }
            if self.should_fail_before(action, failure) {
                return failure;
            }
            frame
                .events
                .push(RecordedEvent::Texture(recorded_texture_event(action)));
            self.index += 1;
            self.applied += 1;
        }
        None
    }

    fn record_remaining(
        &mut self,
        frame: &mut RecordedFrame,
        failure: Option<FailurePoint>,
    ) -> Option<FailurePoint> {
        while let Some(action) = self.actions.get(self.index) {
            if self.should_fail_before(action, failure) {
                return failure;
            }
            frame
                .events
                .push(RecordedEvent::Texture(recorded_texture_event(action)));
            self.index += 1;
            self.applied += 1;
        }
        None
    }

    fn should_fail_before(&self, action: &TextureAction, failure: Option<FailurePoint>) -> bool {
        match failure {
            Some(FailurePoint::BeforeTextureAction(index)) => index == self.index,
            Some(FailurePoint::BeforeTextureOrdinal(ordinal)) => action.ordinal() == Some(ordinal),
            _ => false,
        }
    }
}

fn leading_frame_setup_commands(commands: &[SubmissionCommand]) -> usize {
    let setup = commands
        .get(..FRAME_SETUP_COMMANDS)
        .expect("submission plan must start with the drawable frame setup prefix");
    assert!(
        matches!(
            setup,
            [
                SubmissionCommand::State(StateCommand::BindFramebuffer(_)),
                SubmissionCommand::State(StateCommand::Scissor(_)),
                SubmissionCommand::State(StateCommand::ClearColor(_)),
                SubmissionCommand::State(StateCommand::Clear(_)),
                SubmissionCommand::State(StateCommand::Viewport(_)),
            ]
        ),
        "submission plan frame setup prefix changed"
    );
    FRAME_SETUP_COMMANDS
}

const FRAME_SETUP_COMMANDS: usize = 5;

fn recorded_texture_event(action: &TextureAction) -> RecordedTextureEvent {
    match action {
        TextureAction::CreateAndUpload {
            key,
            ordinal,
            upload,
            reason,
        } => RecordedTextureEvent::CreateUpload {
            key: *key,
            ordinal: *ordinal,
            identity: upload.identity(),
            revision: upload.revision(),
            size: upload.size(),
            reason: *reason,
            upload_bytes: TextureUploadBytes::new(upload.bytes()),
        },
        TextureAction::UploadExisting {
            key,
            ordinal,
            upload,
            reason,
        } => RecordedTextureEvent::UploadExisting {
            key: *key,
            ordinal: *ordinal,
            identity: upload.identity(),
            revision: upload.revision(),
            size: upload.size(),
            reason: *reason,
            upload_bytes: TextureUploadBytes::new(upload.bytes()),
        },
        TextureAction::UploadRegions {
            key,
            ordinal,
            upload,
            since,
        } => RecordedTextureEvent::UploadRegions {
            key: *key,
            ordinal: *ordinal,
            identity: upload.identity(),
            since: *since,
            revision: upload.revision(),
            upload_bytes: TextureUploadBytes::new(
                upload.region_upload_bytes(*since).unwrap_or_default(),
            ),
        },
        TextureAction::SetSampler {
            key,
            sampler,
            ordinal,
        } => RecordedTextureEvent::SetSampler {
            key: *key,
            sampler: *sampler,
            ordinal: *ordinal,
        },
        TextureAction::DeleteResident { key } => RecordedTextureEvent::DeleteResident { key: *key },
        TextureAction::ForgetResident { key } => RecordedTextureEvent::ForgetResident { key: *key },
        TextureAction::ForgetAllResidents => RecordedTextureEvent::ForgetAll,
    }
}

#[cfg(test)]
mod tests;
