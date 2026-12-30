//! The one shader pair, as the GPU's own program binaries (GXP).
//!
//! GXM takes compiled programs only. Sony's compiler is not ours to use or
//! ship, and the open ones are large C++ programs every developer would have
//! to build, so this module writes the two small programs out itself, one
//! 64-bit USSE instruction at a time. Nothing is read from a file and no
//! tool is needed: the words are checked by the tests below on any machine.
//!
//! In Cg the pair would read:
//!
//! ```text
//! void vertex(float4 position, float4 multiply, float4 add, float2 uv,
//!             out float4 : POSITION, out float2 : TEXCOORD0,
//!             out float4 : TEXCOORD1, out float4 : TEXCOORD2)
//! { /* each copied across */ }
//!
//! half4 fragment(float2 uv : TEXCOORD0, float4 multiply : TEXCOORD1,
//!                float4 add : TEXCOORD2, uniform sampler2D texture)
//! {
//!     float4 texel = tex2D(texture, uv);      // premultiplied
//!     float4 offset = texel.a * add;
//!     float4 color = texel * multiply;
//!     color.rgb = min(color.rgb + offset.rgb, offset.a);
//!     return color;
//! }
//! ```
//!
//! `geometry::ColorTerms` says what `multiply` and `add` hold. The minimum is
//! the clamp of a colour to 1 before it is multiplied by its alpha: without
//! it a white flash would swell the soft edge of a sprite.
//!
//! Colours travel as texture coordinates and not as `COLOR0`: an inverted
//! draw multiplies by a negative number, which a colour register is not
//! known to carry.
//!
//! The container layout and the instruction fields come from the MIT-licensed
//! `libvita2d` sample programs and the MIT-licensed `open-shacccg` encoder's
//! field tables; no program is copied from either.

/// A program ready for the shader patcher: 16-byte alignment is not needed,
/// 8-byte alignment (the instructions') is.
pub(crate) type Program = Box<[u64]>;

/// Where each vertex attribute is loaded: the first primary-attribute
/// register of each, in the order position, multiply, add, texture
/// coordinate. Vectors start on multiples of four.
pub(crate) const POSITION_REGISTER: u16 = 0;
pub(crate) const MULTIPLY_REGISTER: u16 = 4;
pub(crate) const ADD_REGISTER: u16 = 8;
pub(crate) const UV_REGISTER: u16 = 12;

const HEADER_BYTES: usize = 0x98;
const WORD: usize = 4;

const PHASE_START: u64 = 0xfa44_0700_0000_0000;
const NO_OPERATION: u64 = 0xf800_0940_0000_0000;
/// Hand the output registers to the rasteriser and end.
const EMIT_VERTEX: u64 = 0xfb27_5000_a020_0000;

/// The GPU may run other work between two instructions, and an internal
/// register is not kept across that. This bit forbids it between the two
/// instructions that follow the one that has it, as in every sample program.
/// Packing instructions have it in bit 54 instead.
const NO_SWITCH_AFTER_NEXT: u64 = 1 << 43;

/// Register banks as source operands name them.
const PRIMARY: u64 = 2;
const TEMPORARY: u64 = 0;
/// The first of the internal vector registers, in the numbering of vector
/// arithmetic; the second follows it.
const INTERNAL_0: u64 = 60;
const INTERNAL_1: u64 = 61;

/// Copy pairs of registers from primary attributes to outputs. `to` and
/// `from` count registers and must be even; `pairs` is 1 to 4.
const fn move_to_output(to: u64, from: u64, pairs: u64) -> u64 {
    const BASE: u64 = 0x3880_0521_8300_0000;
    BASE | (pairs - 1) << 44 | (to / 2) << 18 | (from / 2) << 6
}

/// Move the sampled colour from four primary attributes, starting at
/// `from`, into the first internal register.
const fn load_texel(from: u64) -> u64 {
    const BASE: u64 = 0x40c0_0dbc_af99_8000;
    BASE | (from / 2) << 8 | (from / 2 + 1) << 1
}

/// Pack the first internal register to four half floats in the program's
/// result register.
const STORE_RESULT: u64 = 0x4081_0d7e_2019_bc00;

#[derive(Clone, Copy)]
enum Operation {
    Multiply = 0,
    Add = 1,
    Minimum = 5,
}

/// The second operand's component order: these are the only two used of the
/// eight the instruction offers.
#[derive(Clone, Copy)]
enum Order {
    Wwww = 3,
    Xyzw = 4,
}

const RGBA: u64 = 0b1111;
const RGB: u64 = 0b0111;

/// `result = first (operation) second`, four floats at once, writing the
/// components in `mask`. `first` is a bank and a register number in that
/// bank's units (pairs for primary attributes); the second operand and the
/// result are internal registers.
const fn vector(
    operation: Operation,
    mask: u64,
    result: u64,
    first: (u64, u64),
    second: u64,
    order: Order,
) -> u64 {
    const OPCODE: u64 = 0b00001 << 59;
    const SKIP_INVALID: u64 = 1 << 55;
    // The first operand in its own order, x y z w: twelve bits in four
    // separate fields.
    const FIRST_XYZW: u64 = 0b01 << 53 | 0b1 << 50 | 0b01 << 34 | 0b0001000 << 15;
    OPCODE
        | SKIP_INVALID
        | FIRST_XYZW
        | (order as u64) << 44
        | mask << 39
        | first.0 << 30
        | TEMPORARY << 28
        | result << 22
        | (operation as u64) << 12
        | first.1 << 6
        | second
}

/// One entry of a program's parameter table.
struct Parameter {
    name: &'static str,
    /// Category, type, component count and container, packed as the format
    /// has them.
    description: u32,
    resource: u32,
}

/// Attributes are listed with four components whatever they hold, as the
/// sample programs' are.
const FLOAT_ATTRIBUTE: u32 = 0x0000_0400;
/// A texture whose texels arrive as floats. As halves it would be `0x0002_0402`.
const FLOAT_SAMPLER_2D: u32 = 0x0001_0402;

/// What differs between the two programs' headers.
struct Shape<'a> {
    flags: u32,
    texture_units: u32,
    primary_registers: u32,
    identity: [u32; 2],
    /// The block after the header: a vertex program's outputs, or a fragment
    /// program's inputs.
    interface: &'a [u32],
    code: &'a [u64],
    parameters: &'a [Parameter],
}

/// Lay a program out: header, interface, instructions, register containers,
/// parameters, names. Offsets in the format count from the field that holds
/// them.
fn assemble(shape: &Shape<'_>) -> Program {
    const PARAMETER_BYTES: usize = 16;
    // An empty block of 32-bit registers the format always has.
    const CONTAINERS: [u32; 2] = [0x13, 0x0002_0000];
    const CONSTANT_REGISTERS: u32 = 2;

    let setup = HEADER_BYTES + shape.interface.len() * WORD;
    let code = (setup + WORD).next_multiple_of(8);
    let containers = code + size_of_val(shape.code);
    let parameters = containers + size_of_val(&CONTAINERS);
    let names = parameters + shape.parameters.len() * PARAMETER_BYTES;
    let name_bytes: usize = shape.parameters.iter().map(|p| p.name.len() + 1).sum();
    let size = names + name_bytes;

    let mut bytes = vec![0u8; size.next_multiple_of(8)];
    let mut word = |at: usize, value: u32| {
        bytes[at..at + WORD].copy_from_slice(&value.to_le_bytes());
    };
    word(0x00, u32::from_le_bytes(*b"GXP\0"));
    word(0x04, 0x0000_0401);
    word(0x08, size as u32);
    word(0x0c, shape.identity[0]);
    word(0x10, shape.identity[1]);
    word(0x14, shape.flags);
    word(0x1c, shape.texture_units);
    word(0x24, shape.parameters.len() as u32);
    word(0x2c, (HEADER_BYTES - 0x2c) as u32);
    word(0x30, shape.primary_registers | CONSTANT_REGISTERS << 16);
    word(0x38, 0x0001_0000);
    word(0x3c, shape.code.len() as u32);
    word(0x5c, 2);
    word(0x90, 1);
    for (field, target) in [
        (0x28, parameters),
        (0x40, code),
        // The program run once ahead of the draw is empty.
        (0x48, setup),
        (0x4c, setup),
        (0x68, containers),
        (0x74, containers),
        (0x7c, parameters),
        (0x84, containers),
        (0x8c, containers),
        (0x94, containers),
    ] {
        word(field, (target - field) as u32);
    }
    for (index, value) in shape.interface.iter().enumerate() {
        word(HEADER_BYTES + index * WORD, *value);
    }
    for (index, instruction) in shape.code.iter().enumerate() {
        word(code + index * 8, *instruction as u32);
        word(code + index * 8 + WORD, (*instruction >> 32) as u32);
    }
    word(containers, CONTAINERS[0]);
    word(containers + WORD, CONTAINERS[1]);
    let mut name = names;
    for (index, parameter) in shape.parameters.iter().enumerate() {
        let entry = parameters + index * PARAMETER_BYTES;
        word(entry, (name - entry) as u32);
        word(entry + 4, parameter.description);
        word(entry + 8, 1);
        word(entry + 12, parameter.resource);
        name += parameter.name.len() + 1;
    }
    let mut name = names;
    for parameter in shape.parameters {
        bytes[name..name + parameter.name.len()].copy_from_slice(parameter.name.as_bytes());
        name += parameter.name.len() + 1;
    }
    bytes
        .as_chunks::<8>()
        .0
        .iter()
        .map(|chunk| u64::from_le_bytes(*chunk))
        .collect()
}

/// The vertex program: every attribute copied to its output.
pub(crate) fn vertex_program() -> Program {
    /// Position, then texture coordinates packed in order: 2, 4 and 4.
    const OUTPUT_REGISTERS: u32 = 14;
    const HAS_POSITION: u32 = 0x1000;
    /// Three bits a coordinate set: 1 for x and y, 2 for z, 4 for w.
    const COORDINATE_SETS: u32 = 0b001 | 0b111 << 3 | 0b111 << 6;
    /// Four for each of the four attributes, though the last fills two.
    const ATTRIBUTE_REGISTERS: u32 = 16;
    const REGISTERS_READ: u32 = 14;

    let interface = [
        // A bit for every attribute register the program reads.
        (1 << REGISTERS_READ) - 1,
        0,
        0,
        0,
        OUTPUT_REGISTERS << 24 | HAS_POSITION,
        COORDINATE_SETS,
        0,
    ];
    let code = [
        PHASE_START,
        move_to_output(0, POSITION_REGISTER as u64, 2),
        move_to_output(4, UV_REGISTER as u64, 1),
        move_to_output(6, MULTIPLY_REGISTER as u64, 2),
        move_to_output(10, ADD_REGISTER as u64, 2),
        EMIT_VERTEX,
    ];
    let attribute = |name, register: u16| Parameter {
        name,
        description: FLOAT_ATTRIBUTE,
        resource: register.into(),
    };
    assemble(&Shape {
        flags: 0x0001_0000,
        texture_units: 0,
        primary_registers: ATTRIBUTE_REGISTERS,
        identity: [0x5247_4556, 0x0000_0001],
        interface: &interface,
        code: &code,
        parameters: &[
            attribute("position", POSITION_REGISTER),
            attribute("multiply", MULTIPLY_REGISTER),
            attribute("add", ADD_REGISTER),
            attribute("uv", UV_REGISTER),
        ],
    })
}

/// The fragment program: the sampled texel times `multiply`, plus its alpha
/// times `add`, no brighter than its alpha allows.
pub(crate) fn fragment_program() -> Program {
    /// An input the rasteriser interpolates: which coordinate set, four
    /// floats of it, and whether it is the last of them.
    const fn interpolated(set: u32, last: bool) -> [u32; 4] {
        [0x0cc0_000f | set << 12 | (last as u32) << 25, 0, 0x30, 0]
    }
    /// The texture of unit 0 sampled at coordinate set 0 before the program
    /// starts, as four floats.
    const SAMPLED: [u32; 4] = [0x0000_f900, 0, 0xc0, 0x30];
    // Where those land: four registers each, in that order.
    const MULTIPLY: u64 = 0;
    const ADD: u64 = 4;
    const TEXEL: u64 = 8;
    const REGISTERS: u32 = 12;
    const RESULT_IS_HALF4: u32 = 0x0401_0000;
    const INPUTS: u32 = 3;
    const SAMPLED_INPUTS: u32 = 1;

    let mut interface = vec![
        0,
        0,
        RESULT_IS_HALF4,
        INPUTS | SAMPLED_INPUTS << 16,
        // The inputs follow this field.
        WORD as u32,
    ];
    for input in [interpolated(1, false), interpolated(2, true), SAMPLED] {
        interface.extend(input);
    }
    let code = [
        PHASE_START,
        NO_OPERATION,
        load_texel(TEXEL),
        // offset = add * texel.a
        vector(
            Operation::Multiply,
            RGBA,
            INTERNAL_1,
            (PRIMARY, ADD / 2),
            INTERNAL_0,
            Order::Wwww,
        ) | NO_SWITCH_AFTER_NEXT,
        // color = multiply * texel
        vector(
            Operation::Multiply,
            RGBA,
            INTERNAL_0,
            (PRIMARY, MULTIPLY / 2),
            INTERNAL_0,
            Order::Xyzw,
        ) | NO_SWITCH_AFTER_NEXT,
        // color.rgb += offset.rgb
        vector(
            Operation::Add,
            RGB,
            INTERNAL_0,
            (TEMPORARY, INTERNAL_0),
            INTERNAL_1,
            Order::Xyzw,
        ) | NO_SWITCH_AFTER_NEXT,
        // color.rgb = min(color.rgb, offset.a)
        vector(
            Operation::Minimum,
            RGB,
            INTERNAL_0,
            (TEMPORARY, INTERNAL_0),
            INTERNAL_1,
            Order::Wwww,
        ),
        STORE_RESULT,
    ];
    /// Set in every sample program: the first with a texture sampled ahead,
    /// the second with interpolated inputs.
    const FRAGMENT: u32 = 0x1;
    const HAS_SAMPLED: u32 = 0x800;
    const HAS_INTERPOLATED: u32 = 0x1000;
    assemble(&Shape {
        flags: FRAGMENT | HAS_SAMPLED | HAS_INTERPOLATED,
        texture_units: 1,
        primary_registers: REGISTERS,
        identity: [0x5247_4546, 0x0000_0001],
        interface: &interface,
        code: &code,
        parameters: &[Parameter {
            name: "image",
            description: FLOAT_SAMPLER_2D,
            resource: 0,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Instructions of the MIT-licensed libvita2d sample programs, which
    /// run on the hardware: the encoders must give the same bits for the
    /// same operation.
    #[test]
    fn encoders_reproduce_known_instructions() {
        // clear_v: o0.xy = pa0.xy differs in its source only; color_v moves
        // pa4..pa7 to o4..o7, with the bit that this pair leaves off.
        assert_eq!(
            move_to_output(4, 4, 2) | NO_SWITCH_AFTER_NEXT,
            0x3880_1d21_8308_0080
        );
        assert_eq!(
            move_to_output(4, 4, 1) | NO_SWITCH_AFTER_NEXT,
            0x3880_0d21_8308_0080
        );
        // texture_tint_f: i0 = the texel at pa0.
        assert_eq!(load_texel(0), 0x40c0_0dbc_af99_8002);
        // texture_tint_f: i0 = sa0 * i0.
        const CONSTANT: u64 = 3;
        assert_eq!(
            vector(
                Operation::Multiply,
                RGBA,
                INTERNAL_0,
                (CONSTANT, 0),
                INTERNAL_0,
                Order::Xyzw
            ),
            0x08a4_4784_cf04_003c
        );
    }

    fn word(program: &Program, at: usize) -> usize {
        let pair = program[at / 8];
        (if at.is_multiple_of(8) {
            pair as u32
        } else {
            (pair >> 32) as u32
        }) as usize
    }

    fn check(program: &Program, instructions: usize, parameters: &[&str]) {
        let bytes: Vec<u8> = program.iter().flat_map(|w| w.to_le_bytes()).collect();
        assert_eq!(&bytes[..4], b"GXP\0");
        let size = word(program, 8);
        assert!(size <= bytes.len() && bytes.len() - size < 8);
        assert_eq!(word(program, 0x3c), instructions);
        let code = 0x40 + word(program, 0x40);
        assert!(code.is_multiple_of(8));
        assert_eq!(program[code / 8], PHASE_START);
        assert_eq!(word(program, 0x24), parameters.len());
        let table = 0x28 + word(program, 0x28);
        for (index, expected) in parameters.iter().enumerate() {
            let entry = table + index * 16;
            let name = entry + word(program, entry);
            let end = name + bytes[name..].iter().position(|b| *b == 0).unwrap();
            assert_eq!(&bytes[name..end], expected.as_bytes());
        }
    }

    #[test]
    fn programs_are_whole() {
        check(&vertex_program(), 6, &["position", "multiply", "add", "uv"]);
        check(&fragment_program(), 8, &["image"]);
    }

    /// An internal register is in use from the third instruction to the last,
    /// so of the four that calculate, the last does not carry the bit.
    #[test]
    fn nothing_else_runs_while_an_internal_register_is_in_use() {
        let program = fragment_program();
        let code = (0x40 + word(&program, 0x40)) / 8;
        let marked = |at: usize| program[code + at] & NO_SWITCH_AFTER_NEXT != 0;
        assert_eq!([3, 4, 5, 6].map(marked), [true, true, true, false]);
        assert!(marked(1), "the empty instruction, for the third and fourth");
        // Packing has it in another place.
        assert_ne!(program[code + 2] & 1 << 54, 0);
        assert_eq!(program[code + 7] & 1 << 54, 0);
    }

    /// The libvita2d sample programs declare four registers an attribute, and
    /// name a sampler by the form its texels arrive in.
    #[test]
    fn declarations_match_the_sample_programs() {
        assert_eq!(word(&vertex_program(), 0x30) & 0xffff, 16);
        let program = fragment_program();
        let table = 0x28 + word(&program, 0x28);
        assert_eq!(word(&program, table + 4), 0x0001_0402);
    }

    /// The fragment inputs sit where the header says they do.
    #[test]
    fn fragment_inputs_follow_their_offset() {
        let program = fragment_program();
        let interface = 0x2c + word(&program, 0x2c);
        let count = word(&program, interface + 0x0c) & 0xffff;
        assert_eq!(count, 3);
        let first = interface + 0x10 + word(&program, interface + 0x10);
        assert_eq!(word(&program, first), 0x0cc0_100f);
        assert_eq!(word(&program, first + 16), 0x0ec0_200f);
        assert_eq!(word(&program, first + 32), 0xf900);
        let code = 0x40 + word(&program, 0x40);
        assert!(first + 48 <= code);
    }
}
