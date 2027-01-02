//! Drawing recipes for game callbacks and host-independent geometry tests.
use engine::prelude::*;

// ANCHOR: place-marker
pub fn place_marker(
    ctx: &mut FrameContext<'_>,
    layer: LayerId,
    image: Image,
) -> engine::Result<ItemId> {
    ctx.renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer)
            .origin(vec2(32., 64.))
            .position(vec2(160., 240.)),
    )
}
pub fn move_marker(
    ctx: &mut FrameContext<'_>,
    item: ItemId,
    feet: Vec2,
    left: bool,
) -> engine::Result<()> {
    ctx.renderer
        .update_sprite(item, SpriteMutation::new().position(feet).flip_h(left))
}
// ANCHOR_END: place-marker

// ANCHOR: walk-pair
pub fn walk_pair(ctx: &mut FrameContext<'_>, image: Image) -> engine::Result<[SpriteRegion; 2]> {
    let sheet = ctx.renderer.create_sprite_sheet(image)?;
    let mut cut = |x| {
        ctx.renderer
            .sprite_region(&sheet, SpriteRegionRect::new(x, 129, 128, 128)?)
    };
    Ok([cut(0)?, cut(129)?])
}
// ANCHOR_END: walk-pair

// ANCHOR: play-strip
#[derive(Default)]
pub struct Playback {
    elapsed: std::time::Duration,
}
impl Playback {
    pub fn advance(&mut self, dt: std::time::Duration, count: usize, repeat: bool) -> usize {
        assert!(count > 0);
        self.elapsed = self.elapsed.saturating_add(dt);
        let step = self.elapsed.as_millis() / 120;
        if repeat {
            (step % count as u128) as usize
        } else {
            step.min((count - 1) as u128) as usize
        }
    }
    pub fn play(
        &mut self,
        ctx: &mut FrameContext<'_>,
        item: ItemId,
        frames: &[SpriteRegion],
        repeat: bool,
    ) -> engine::Result<()> {
        let index = self.advance(ctx.dt, frames.len(), repeat);
        let picture = SpriteSource::SpriteRegion(frames[index]);
        ctx.renderer
            .update_sprite(item, SpriteMutation::new().source(picture))
    }
}
// ANCHOR_END: play-strip

// ANCHOR: follow-view
pub struct View {
    pub corner: Vec2,
    pub zoom: f32,
}
impl View {
    pub fn follow(target: Vec2, level: Vec2, screen: Vec2, zoom: f32) -> Self {
        assert!(zoom.is_finite() && zoom > 0.);
        let visible = screen / zoom;
        let travel = level - visible;
        let wanted = target - visible * 0.5;
        let corner =
            wanted.clamp(Vec2::ZERO, travel.max(Vec2::ZERO)) + travel.min(Vec2::ZERO) * 0.5;
        Self { corner, zoom }
    }
    pub fn transform(&self) -> Transform2D {
        Transform2D::scale_uniform(self.zoom) * Transform2D::translation(-self.corner)
    }
    pub fn world(&self, screen_point: Vec2) -> Vec2 {
        self.corner + screen_point / self.zoom
    }
    pub fn hits(&self, point: Option<Vec2>, top_left: Vec2, size: Vec2) -> bool {
        point.is_some_and(|p| {
            let world = self.world(p);
            world.cmpge(top_left).all() && world.cmplt(top_left + size).all()
        })
    }
}
// ANCHOR_END: follow-view

// ANCHOR: select-box
pub fn point_at_box(
    ctx: &mut FrameContext<'_>,
    layer: LayerId,
    target: Vec2,
    level: Vec2,
    zoom: f32,
    top_left: Vec2,
    size: Vec2,
) -> engine::Result<bool> {
    let screen = ctx.renderer.viewport().size.as_vec2();
    let view = View::follow(target, level, screen, zoom);
    ctx.renderer.set_layer_transform(layer, view.transform())?;
    Ok(view.hits(ctx.input.pointer().position(), top_left, size))
}
// ANCHOR_END: select-box

// ANCHOR: boxes-touch
pub fn touching(a: Vec2, a_size: Vec2, b: Vec2, b_size: Vec2) -> bool {
    let a_end = a + a_size;
    let b_end = b + b_size;
    a.x <= b_end.x && b.x <= a_end.x && a.y <= b_end.y && b.y <= a_end.y
}
// ANCHOR_END: boxes-touch

// ANCHOR: reveal-item
pub fn show_at(
    ctx: &mut FrameContext<'_>,
    id: ItemId,
    position: Option<Vec2>,
) -> engine::Result<()> {
    let change = match position {
        Some(p) => SpriteMutation::new().position(p).visible(true),
        None => SpriteMutation::new().visible(false),
    };
    ctx.renderer.update_sprite(id, change)
}
// ANCHOR_END: reveal-item

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scroll_zoom_and_select() {
        let screen = vec2(640., 360.);
        let level = vec2(1200., 600.);
        let target = vec2(500., 200.);
        let view = View::follow(target, level, screen, 2.);
        assert_eq!(view.corner, vec2(340., 110.));
        let p = vec2(480., 210.);
        let q = vec2(280., 200.);
        assert_eq!(view.transform().transform_point(p), q);
        assert_eq!(view.world(q), p);
        assert!(view.hits(Some(q), p, Vec2::ONE));
        assert!(!view.hits(Some(q + vec2(2., 0.)), p, Vec2::ONE));
        assert!(!view.hits(None, p, Vec2::ONE));
        assert_eq!(
            View::follow(level, level, screen, 1.).corner,
            vec2(560., 240.)
        );
        assert_eq!(
            View::follow(Vec2::ZERO, level, screen, 1.).corner,
            Vec2::ZERO
        );
        assert_eq!(
            View::follow(target, vec2(400., 200.), screen, 1.).corner,
            vec2(-120., -80.)
        );
        assert_eq!(
            View::follow(target, vec2(1200., 200.), screen, 1.).corner,
            vec2(180., -80.)
        );
    }
    #[test]
    fn contact_includes_edges_and_corners() {
        let size = vec2(10., 10.);
        for (p, expected) in [
            (vec2(3., 4.), true),
            (vec2(10., 3.), true),
            (size, true),
            (vec2(11., 3.), false),
            (vec2(3., 11.), false),
        ] {
            assert_eq!(touching(Vec2::ZERO, size, p, size), expected);
            assert_eq!(touching(p, size, Vec2::ZERO, size), expected);
        }
    }
    #[test]
    fn clocks_are_independent() {
        let mut a = Playback::default();
        let mut b = Playback::default();
        let ms = std::time::Duration::from_millis;
        assert_eq!(a.advance(ms(350), 2, true), 0);
        assert_eq!(a.advance(ms(10), 2, true), 1);
        assert_eq!(b.advance(ms(10), 2, true), 0);
        assert_eq!(b.advance(ms(470), 2, false), 1);
    }
}
