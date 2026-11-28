//! The image view's engine without a terminal: viewport maths ([`viewport`]:
//! zoom, center, clamp, pointer-anchored zoom, scroll tracks, the two-pane
//! sync), the latest-wins background worker ([`worker`]) and what a picture is
//! ([`info`]). A frontend owns the decoding and the painting.

pub mod info;
pub mod viewport;
pub mod worker;
