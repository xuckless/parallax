//! The part of CSS a drawing needs: [`sheet`] matches rules to elements, [`value`] reads numbers, variables and
//! transforms, [`timing`] reads and runs animations.

pub(crate) mod sheet;
pub(crate) mod timing;
pub(crate) mod value;
