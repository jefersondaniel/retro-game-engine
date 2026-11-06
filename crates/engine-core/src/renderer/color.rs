//! Color values, per-item color transform helpers, and the whole-layer color.
//!
//! This module owns host-facing renderer color data: straight-alpha `Color`, the
//! per-item `ColorTransform` carried through extraction, the `LayerColor` hosts
//! send as uniforms (ADR 0051), and the shared CPU helper that mirrors the
//! shader apply-order contract (ADR 0032). Renderer
//! backends sample texture RGB, desaturate it toward its weighted gray,
//! optionally invert it, multiply by `color_mod`, add RGB, then clamp the
//! straight-alpha color. `color_mod` and `add` are signed and unclamped, so a
//! negative add darkens and a `color_mod` above 1 brightens; only the result
//! clamps.

use anyhow::ensure;

use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const BLACK: Self = Self::rgba(0.0, 0.0, 0.0, 1.0);
    pub const WHITE: Self = Self::rgba(1.0, 1.0, 1.0, 1.0);

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self::rgba(r, g, b, 1.0)
    }

    pub fn modulate(self, other: Self) -> Self {
        Self::rgba(
            self.r * other.r,
            self.g * other.g,
            self.b * other.b,
            self.a * other.a,
        )
    }
}

/// How desaturation weighs red, green, and blue into gray. The weights sum
/// to 1, so white stays white.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrayscaleWeights {
    red: f32,
    green: f32,
}

impl GrayscaleWeights {
    /// ITU-R BT.601 luma: 0.299, 0.587, 0.114. The default.
    pub const REC_601: Self = Self {
        red: 0.299,
        green: 0.587,
    };

    /// Custom weights. Each must be finite and non-negative, and together
    /// they must sum to 1 (within 0.001).
    pub fn new(red: f32, green: f32, blue: f32) -> Result<Self> {
        ensure!(
            [red, green, blue]
                .iter()
                .all(|w| w.is_finite() && *w >= 0.0),
            "grayscale weights must be finite and non-negative, got ({red}, {green}, {blue})"
        );
        ensure!(
            (red + green + blue - 1.0).abs() <= 0.001,
            "grayscale weights must sum to 1, got ({red}, {green}, {blue})"
        );
        Ok(Self { red, green })
    }

    pub const fn red(self) -> f32 {
        self.red
    }

    pub const fn green(self) -> f32 {
        self.green
    }

    pub fn blue(self) -> f32 {
        1.0 - self.red - self.green
    }
}

impl Default for GrayscaleWeights {
    fn default() -> Self {
        Self::REC_601
    }
}

/// A per-item color effect, applied in the shader in this order (ADR 0032):
/// desaturate the sampled color toward its gray (`grayscale_weights`), invert
/// it, multiply by the item's `color_mod`, add `add`, then clamp.
///
/// Palette-style effects of the form `(color + add) * mul` map to
/// `color_mod = mul` and `add = add * mul`, with no texture change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorTransform {
    add: Color,
    invert: bool,
    desaturate: f32,
    weights: GrayscaleWeights,
}

impl ColorTransform {
    pub const fn identity() -> Self {
        Self {
            add: Color::BLACK,
            invert: false,
            desaturate: 0.0,
            weights: GrayscaleWeights::REC_601,
        }
    }

    pub const fn flash(add: Color) -> Self {
        Self::identity().add(add)
    }

    pub fn grayscale(amount: f32) -> Self {
        Self::identity().desaturate(amount)
    }

    pub const fn inverted() -> Self {
        Self::identity().with_invert()
    }

    pub const fn add_color(self) -> Color {
        self.add
    }

    /// Whether the transform leaves colors unchanged. Renderers draw these
    /// with a cheaper shader that skips the add, invert, and desaturate math.
    pub fn is_identity(self) -> bool {
        self.add.r == 0.0
            && self.add.g == 0.0
            && self.add.b == 0.0
            && !self.invert
            && self.desaturate == 0.0
    }

    pub const fn is_inverted(self) -> bool {
        self.invert
    }

    pub const fn desaturate_amount(self) -> f32 {
        self.desaturate
    }

    pub const fn grayscale_weights(self) -> GrayscaleWeights {
        self.weights
    }

    /// Add RGB after the multiply. Signed and unclamped: negative values
    /// darken. Alpha is ignored.
    pub const fn add(mut self, add: Color) -> Self {
        self.add = Color::rgb(add.r, add.g, add.b);
        self
    }

    pub fn desaturate(mut self, amount: f32) -> Self {
        self.desaturate = amount.clamp(0.0, 1.0);
        self
    }

    /// Weights that `desaturate` uses to compute gray.
    pub const fn with_grayscale_weights(mut self, weights: GrayscaleWeights) -> Self {
        self.weights = weights;
        self
    }

    pub const fn with_invert(mut self) -> Self {
        self.invert = true;
        self
    }

    pub const fn without_invert(mut self) -> Self {
        self.invert = false;
        self
    }
}

impl Default for ColorTransform {
    fn default() -> Self {
        Self::identity()
    }
}

/// A color effect on everything a layer draws, set with
/// `Renderer::set_layer_color` (ADR 0051, ADR 0056).
///
/// Every item's color is computed as usual, then multiplied by `multiply` and
/// given `add`, and only then clamped and blended. A layer can also grey and
/// invert what it draws: the sample is greyed by the layer's amount on top of
/// the item's own and inverted when either inverts, before the item's color
/// and the layer's multiply and add. An inversion of the layer's and one of the
/// item's don't cancel. So it acts on each item as
/// it is drawn, exactly as if each item's `color_mod` and `ColorTransform` add
/// had been changed, and an additive glow on a fading layer fades with it. It
/// is not a picture composited over the layer: items fade one by one, so
/// overlapping items show through each other as their alpha drops.
///
/// Changing it never rebuilds the layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerColor {
    multiply: Color,
    add: Color,
    invert: bool,
    /// How far toward grey, zero through one.
    desaturate: f32,
    grayscale_weights: GrayscaleWeights,
}

impl LayerColor {
    /// Leaves colors unchanged. The default.
    pub const fn identity() -> Self {
        Self {
            multiply: Color::WHITE,
            add: Color::rgba(0.0, 0.0, 0.0, 1.0),
            invert: false,
            desaturate: 0.0,
            grayscale_weights: GrayscaleWeights::REC_601,
        }
    }

    /// Multiply every item's color, alpha included.
    pub const fn tint(color: Color) -> Self {
        Self::identity().multiply(color)
    }

    /// Multiply every item's alpha by `alpha`, clamped to zero through one.
    pub fn opacity(alpha: f32) -> Self {
        Self::tint(Color::rgba(1.0, 1.0, 1.0, alpha.clamp(0.0, 1.0)))
    }

    /// Move every item's color toward `color`: zero leaves items unchanged,
    /// one paints their visible pixels solid `color`. `amount` is clamped to
    /// zero through one, and alpha is unchanged, so transparent pixels stay
    /// transparent.
    pub fn fade_to(color: Color, amount: f32) -> Self {
        let amount = amount.clamp(0.0, 1.0);
        let keep = 1.0 - amount;
        Self::tint(Color::rgb(keep, keep, keep)).add(Color::rgb(
            color.r * amount,
            color.g * amount,
            color.b * amount,
        ))
    }

    /// The color each item's color is multiplied by.
    pub const fn multiply_color(self) -> Color {
        self.multiply
    }

    /// The RGB added after the multiply. Its alpha is not used.
    pub const fn add_color(self) -> Color {
        self.add
    }

    /// Whether this adds any color. Adding needs the shader program with the
    /// color effects math; a plain multiply costs nothing per pixel.
    pub fn adds_color(self) -> bool {
        self.add.r != 0.0 || self.add.g != 0.0 || self.add.b != 0.0
    }

    /// Whether this needs the shader program with the color effects math:
    /// it adds, greys or inverts. A plain multiply doesn't.
    pub fn needs_color_effects(self) -> bool {
        self.adds_color() || self.invert || self.desaturate > 0.0
    }

    /// Whether every item's sampled color is inverted.
    pub const fn is_inverted(self) -> bool {
        self.invert
    }

    /// How far every item's sampled color moves toward its grey, zero
    /// through one.
    pub const fn desaturate_amount(self) -> f32 {
        self.desaturate
    }

    /// The weights of the layer's grey, Rec. 601 unless set.
    pub const fn grayscale_weights(self) -> GrayscaleWeights {
        self.grayscale_weights
    }

    /// Invert every item's sampled color, before its own color and the
    /// layer's multiply and add.
    pub const fn with_invert(mut self) -> Self {
        self.invert = true;
        self
    }

    /// Move every item's sampled color toward its grey by `amount`, clamped to
    /// zero through one, on top of the item's own greying.
    pub fn desaturate(mut self, amount: f32) -> Self {
        self.desaturate = amount.clamp(0.0, 1.0);
        self
    }

    /// The weights of the layer's grey. An item greyed by both its own
    /// transform and the layer uses these.
    pub const fn with_grayscale_weights(mut self, weights: GrayscaleWeights) -> Self {
        self.grayscale_weights = weights;
        self
    }

    /// An item's greying, inversion and weights with this layer's folded in,
    /// as the vertex shader folds them.
    pub(crate) fn fold_effects(self, transform: ColorTransform) -> ColorTransform {
        let kept = (1.0 - transform.desaturate_amount()) * (1.0 - self.desaturate);
        let mut folded = transform.desaturate(1.0 - kept);
        if self.desaturate > 0.0 {
            folded = folded.with_grayscale_weights(self.grayscale_weights);
        }
        if self.invert {
            folded = folded.with_invert();
        }
        folded
    }

    /// Replace the multiply. Signed and unclamped, like `color_mod`.
    pub const fn multiply(mut self, color: Color) -> Self {
        self.multiply = color;
        self
    }

    /// Replace the RGB added after the multiply. Signed and unclamped:
    /// negative values darken. Alpha is ignored.
    pub const fn add(mut self, color: Color) -> Self {
        self.add = Color::rgb(color.r, color.g, color.b);
        self
    }

    /// An item's `color_mod` and transform with this color folded in, for
    /// extraction paths that bake the layer into primitives. Equal to what
    /// the vertex shader does with `u_layer_multiply` and `u_layer_add`.
    pub(crate) fn bake(
        self,
        color_mod: Color,
        transform: ColorTransform,
    ) -> (Color, ColorTransform) {
        let transform = self.fold_effects(transform);
        let add = transform.add_color();
        (
            color_mod.modulate(self.multiply),
            transform.add(Color::rgb(
                add.r * self.multiply.r + self.add.r,
                add.g * self.multiply.g + self.add.g,
                add.b * self.multiply.b + self.add.b,
            )),
        )
    }
}

impl Default for LayerColor {
    fn default() -> Self {
        Self::identity()
    }
}

/// CPU mirror of the shader's color transform, for tests and CPU reference
/// paths; it must stay in step with `engine-gl`'s fragment shader.
#[allow(dead_code)]
pub(crate) fn apply_color_transform(
    sample: Color,
    color_mod: Color,
    transform: ColorTransform,
) -> Color {
    let desaturate = transform.desaturate_amount();
    let weights = transform.grayscale_weights();
    let luma = sample.r * weights.red() + sample.g * weights.green() + sample.b * weights.blue();
    let mut r = sample.r + (luma - sample.r) * desaturate;
    let mut g = sample.g + (luma - sample.g) * desaturate;
    let mut b = sample.b + (luma - sample.b) * desaturate;
    if transform.is_inverted() {
        r = 1.0 - r;
        g = 1.0 - g;
        b = 1.0 - b;
    }
    let add = transform.add_color();
    r = r * color_mod.r + add.r;
    g = g * color_mod.g + add.g;
    b = b * color_mod.b + add.b;
    let a = sample.a * color_mod.a;
    Color::rgba(
        r.clamp(0.0, 1.0),
        g.clamp(0.0, 1.0),
        b.clamp(0.0, 1.0),
        a.clamp(0.0, 1.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Color, b: Color) -> bool {
        [a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a]
            .iter()
            .all(|d| d.abs() < 1e-5)
    }

    #[test]
    fn invert_applies_before_the_multiply_and_add() {
        let sample = Color::rgba(0.2, 0.4, 0.6, 1.0);
        let tint = Color::rgba(0.5, 0.5, 0.5, 1.0);
        let transform = ColorTransform::inverted().add(Color::rgb(0.1, 0.0, -0.1));
        assert!(close(
            apply_color_transform(sample, tint, transform),
            Color::rgba(0.8 * 0.5 + 0.1, 0.6 * 0.5, 0.4 * 0.5 - 0.1, 1.0)
        ));
    }

    #[test]
    fn palette_style_effects_map_to_color_mod_and_add() {
        // (color + add) * mul, as palette effects define it.
        let (add, mul) = (Color::rgb(0.25, -0.5, 0.0), Color::rgb(0.5, 2.0, 1.0));
        let sample = Color::rgba(0.3, 0.6, 0.9, 1.0);
        let transform =
            ColorTransform::identity().add(Color::rgb(add.r * mul.r, add.g * mul.g, add.b * mul.b));
        let expected = Color::rgba(
            (0.3 + 0.25) * 0.5,
            ((0.6_f32 - 0.5) * 2.0).clamp(0.0, 1.0),
            0.9,
            1.0,
        );
        assert!(close(
            apply_color_transform(sample, mul, transform),
            expected
        ));
    }

    #[test]
    fn desaturation_uses_the_selected_grayscale_weights() {
        let weights = GrayscaleWeights::new(0.3125, 0.4375, 0.25).unwrap();
        let sample = Color::rgba(1.0, 0.0, 0.0, 1.0);
        let gray = apply_color_transform(
            sample,
            Color::WHITE,
            ColorTransform::grayscale(1.0).with_grayscale_weights(weights),
        );
        assert!(close(gray, Color::rgba(0.3125, 0.3125, 0.3125, 1.0)));
        let rec601 = apply_color_transform(sample, Color::WHITE, ColorTransform::grayscale(1.0));
        assert!(close(rec601, Color::rgba(0.299, 0.299, 0.299, 1.0)));
    }

    #[test]
    fn grayscale_weights_must_be_non_negative_and_sum_to_one() {
        assert!(GrayscaleWeights::new(0.5, 0.5, 0.0).is_ok());
        assert!(GrayscaleWeights::new(0.5, 0.6, 0.0).is_err());
        assert!(GrayscaleWeights::new(-0.1, 0.6, 0.5).is_err());
        assert!(GrayscaleWeights::new(f32::NAN, 0.5, 0.5).is_err());
        assert!((GrayscaleWeights::REC_601.blue() - 0.114).abs() < 1e-6);
    }

    #[test]
    fn a_layer_color_applies_after_the_item_color_and_before_the_clamp() {
        let sample = Color::rgba(0.2, 0.4, 0.6, 0.5);
        let item_mod = Color::rgba(0.5, 1.0, 1.0, 0.8);
        let item = ColorTransform::inverted().add(Color::rgb(0.1, 0.0, -0.1));
        let layer =
            LayerColor::tint(Color::rgba(0.5, 0.25, 1.0, 0.5)).add(Color::rgb(0.0, 0.25, 0.1));

        let (color_mod, transform) = layer.bake(item_mod, item);
        let baked = apply_color_transform(sample, color_mod, transform);

        let unlayered = apply_color_transform(sample, item_mod, item);
        assert!(close(
            baked,
            Color::rgba(
                unlayered.r * 0.5,
                unlayered.g * 0.25 + 0.25,
                unlayered.b + 0.1,
                unlayered.a * 0.5,
            ),
        ));
    }

    #[test]
    fn the_identity_layer_color_changes_nothing() {
        let item = ColorTransform::flash(Color::rgb(0.1, 0.2, 0.3));
        let tint = Color::rgba(0.5, 0.6, 0.7, 0.8);
        assert_eq!(LayerColor::identity().bake(tint, item), (tint, item));
        assert!(!LayerColor::identity().adds_color());
        assert_eq!(LayerColor::default(), LayerColor::identity());
    }

    #[test]
    fn fading_to_a_color_reaches_it_and_keeps_alpha() {
        let sample = Color::rgba(0.2, 0.4, 0.6, 0.5);
        let target = Color::rgba(1.0, 0.5, 0.0, 0.25);
        let at = |amount| {
            let (color_mod, transform) =
                LayerColor::fade_to(target, amount).bake(Color::WHITE, ColorTransform::identity());
            apply_color_transform(sample, color_mod, transform)
        };
        assert!(close(at(0.0), sample));
        assert!(close(at(1.0), Color::rgba(1.0, 0.5, 0.0, 0.5)));
        assert!(close(at(0.5), Color::rgba(0.6, 0.45, 0.3, 0.5)));
        assert!(close(at(7.0), at(1.0)), "amount clamps");
        assert!(LayerColor::fade_to(Color::WHITE, 0.5).adds_color());
        assert!(!LayerColor::fade_to(Color::BLACK, 0.5).adds_color());
    }

    #[test]
    fn a_layer_greys_and_inverts_before_its_multiply_and_add() {
        let sample = Color::rgba(0.2, 0.4, 0.6, 1.0);
        let layer = LayerColor::tint(Color::rgb(0.5, 0.5, 0.5))
            .add(Color::rgb(0.1, 0.0, 0.0))
            .with_invert()
            .desaturate(1.0);
        assert!(layer.needs_color_effects());
        let (color_mod, transform) = layer.bake(Color::WHITE, ColorTransform::identity());
        let baked = apply_color_transform(sample, color_mod, transform);
        let grey = 0.2 * 0.299 + 0.4 * 0.587 + 0.6 * 0.114;
        let expected = (1.0 - grey) * 0.5;
        assert!(close(
            baked,
            Color::rgba(expected + 0.1, expected, expected, 1.0)
        ));
    }

    #[test]
    fn a_layer_greys_on_top_of_an_item_and_either_inverts() {
        let item = ColorTransform::grayscale(0.5).with_invert();
        let folded = LayerColor::identity()
            .desaturate(0.5)
            .with_invert()
            .fold_effects(item);
        assert!((folded.desaturate_amount() - 0.75).abs() < 1e-6);
        assert!(folded.is_inverted());
        assert!(!LayerColor::identity().needs_color_effects());
        assert!(LayerColor::identity().with_invert().needs_color_effects());
    }

    #[test]
    fn opacity_only_scales_alpha() {
        let color = LayerColor::opacity(0.25);
        assert_eq!(color.multiply_color(), Color::rgba(1.0, 1.0, 1.0, 0.25));
        assert!(!color.adds_color());
        assert_eq!(LayerColor::opacity(4.0), LayerColor::identity());
    }
}
