//! Color values and per-item color transform helpers.
//!
//! This module owns host-facing renderer color data: straight-alpha `Color`, the
//! per-item `ColorTransform` carried through extraction, and the shared CPU
//! helper that mirrors the shader apply-order contract. Renderer backends sample
//! texture RGB, desaturate it, multiply by `color_mod`, add RGB, optionally
//! invert RGB, then clamp the final straight-alpha color.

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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorTransform {
    add: Color,
    invert: bool,
    desaturate: f32,
}

impl ColorTransform {
    pub const fn identity() -> Self {
        Self {
            add: Color::BLACK,
            invert: false,
            desaturate: 0.0,
        }
    }

    pub const fn flash(add: Color) -> Self {
        Self {
            add: Color::rgb(add.r, add.g, add.b),
            invert: false,
            desaturate: 0.0,
        }
    }

    pub fn grayscale(amount: f32) -> Self {
        Self::identity().desaturate(amount)
    }

    pub const fn inverted() -> Self {
        Self {
            add: Color::BLACK,
            invert: true,
            desaturate: 0.0,
        }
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

    pub const fn add(mut self, add: Color) -> Self {
        self.add = Color::rgb(add.r, add.g, add.b);
        self
    }

    pub fn desaturate(mut self, amount: f32) -> Self {
        self.desaturate = amount.clamp(0.0, 1.0);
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

#[allow(dead_code)]
pub(crate) fn apply_color_transform(
    sample: Color,
    color_mod: Color,
    transform: ColorTransform,
) -> Color {
    let desaturate = transform.desaturate_amount();
    let luma = sample.r * 0.299 + sample.g * 0.587 + sample.b * 0.114;
    let mut r = sample.r + (luma - sample.r) * desaturate;
    let mut g = sample.g + (luma - sample.g) * desaturate;
    let mut b = sample.b + (luma - sample.b) * desaturate;
    r *= color_mod.r;
    g *= color_mod.g;
    b *= color_mod.b;
    let a = sample.a * color_mod.a;
    let add = transform.add_color();
    r += add.r;
    g += add.g;
    b += add.b;
    if transform.is_inverted() {
        r = 1.0 - r;
        g = 1.0 - g;
        b = 1.0 - b;
    }
    Color::rgba(
        r.clamp(0.0, 1.0),
        g.clamp(0.0, 1.0),
        b.clamp(0.0, 1.0),
        a.clamp(0.0, 1.0),
    )
}
