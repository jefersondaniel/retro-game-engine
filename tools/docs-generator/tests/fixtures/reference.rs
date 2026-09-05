//! Compiler fixture for public graph and signature conformance.
#![allow(dead_code)]
mod implementation {
    /// A generic payload whose fields and builders share a name.
    pub struct Packet<T: Clone> {
        /// The current payload.
        pub value: T,
    }
    impl<T: Clone> Packet<T> {
        /// Replace the payload.
        pub fn value(&mut self, value: T) {
            self.value = value;
        }
    }
    impl<T: Clone> Packet<T> {
        /// Borrow an item under an explicit lifetime bound.
        pub fn borrow<'a>(&'a self) -> &'a T
        where
            T: 'a,
        {
            &self.value
        }
    }
    /// A payload enum with tuple and named fields.
    pub enum Payload<T> {
        /// No payload.
        Empty,
        /// One payload.
        Tuple(T),
        /// A named payload.
        Named { value: T },
    }
    /// A trait with associated items and a default operation.
    pub trait Factory {
        /// The created output.
        type Output: Clone;
        /// A fixture constant.
        const LIMIT: usize = 2;
        /// Create a value.
        fn create(&self) -> Self::Output;
        /// Describe the factory.
        fn label(&self) -> &'static str {
            "factory"
        }
    }
    #[doc(hidden)]
    pub struct Hidden;
    pub struct PrivateFields(pub u32, u32);
}
pub use implementation::Packet as RenamedPacket;
pub use implementation::{Factory, Hidden, Packet, Payload, PrivateFields};
#[cfg(target_arch = "wasm32")]
pub const WASM_ONLY: bool = true;
/// Argument-position impl Trait must not become an explicit generic parameter.
pub fn accepts_impl(value: impl Into<String>) -> String {
    value.into()
}
/// A macro remains compiler-owned text.
#[macro_export]
macro_rules! packet {
    ($value:expr) => {
        $crate::Packet { value: $value }
    };
}
