//! The bytes a glTF accessor stands for, every offset checked against the buffer. The `gltf` crate's own reader trusts the
//! file: counts, strides and component types that don't fit are a panic there.

use gltf::accessor::{Accessor, DataType, Dimensions};

use super::ModelError;

/// The buffers of a file, by index.
pub struct Buffers(pub Vec<Vec<u8>>);

impl Buffers {
    pub fn view(&self, view: &gltf::buffer::View<'_>) -> Result<&[u8], ModelError> {
        view.offset()
            .checked_add(view.length())
            .and_then(|end| self.0.get(view.buffer().index())?.get(view.offset()..end))
            .ok_or_else(|| {
                ModelError::Invalid(format!("buffer view {} is out of its buffer", view.index()))
            })
    }

    /// The elements of `accessor`, each as its bytes.
    fn elements<'a>(
        &'a self,
        accessor: &Accessor<'_>,
    ) -> Result<impl ExactSizeIterator<Item = &'a [u8]> + use<'a>, ModelError> {
        let index = accessor.index();
        if accessor.sparse().is_some() {
            return Err(ModelError::Unsupported("a sparse accessor".into()));
        }
        let view = accessor
            .view()
            .ok_or_else(|| ModelError::Invalid(format!("accessor {index} has no data")))?;
        let (count, size) = (accessor.count(), accessor.size());
        let stride = view.stride().unwrap_or(size);
        let bytes = count
            .checked_sub(1)
            .filter(|_| stride >= size)
            .and_then(|gaps| gaps.checked_mul(stride)?.checked_add(size))
            .and_then(|length| accessor.offset().checked_add(length))
            .and_then(|end| self.view(&view).ok()?.get(accessor.offset()..end))
            .ok_or_else(|| {
                ModelError::Invalid(format!("accessor {index} reaches out of its buffer"))
            })?;
        Ok(bytes.chunks(stride).map(move |element| &element[..size]))
    }

    /// Vectors of `N` numbers, all finite. Whole numbers are fractions of their type's largest, as glTF has them.
    pub fn vectors<const N: usize>(
        &self,
        accessor: &Accessor<'_>,
        shape: Dimensions,
    ) -> Result<Vec<[f32; N]>, ModelError> {
        let kind = accessor.data_type();
        let number: fn(&[u8]) -> f32 = match (kind, accessor.normalized()) {
            (DataType::F32, _) => |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            (DataType::U8, true) => |b| f32::from(b[0]) / 255.,
            (DataType::U16, true) => |b| f32::from(u16::from_le_bytes([b[0], b[1]])) / 65535.,
            _ => return Err(wrong_type(accessor)),
        };
        if accessor.dimensions() != shape || shape.multiplicity() != N {
            return Err(wrong_type(accessor));
        }
        let vectors: Vec<[f32; N]> = self
            .elements(accessor)?
            .map(|element| {
                std::array::from_fn(|at| number(&element[at * kind.size()..][..kind.size()]))
            })
            .collect();
        match vectors.iter().flatten().all(|number| number.is_finite()) {
            true => Ok(vectors),
            false => Err(ModelError::Invalid(format!(
                "accessor {} has a number that is none",
                accessor.index()
            ))),
        }
    }

    pub fn indices(&self, accessor: &Accessor<'_>) -> Result<Vec<u32>, ModelError> {
        let number: fn(&[u8]) -> u32 = match accessor.data_type() {
            DataType::U8 => |b| u32::from(b[0]),
            DataType::U16 => |b| u32::from(u16::from_le_bytes([b[0], b[1]])),
            DataType::U32 => |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            _ => return Err(wrong_type(accessor)),
        };
        if accessor.dimensions() != Dimensions::Scalar {
            return Err(wrong_type(accessor));
        }
        Ok(self.elements(accessor)?.map(number).collect())
    }
}

fn wrong_type(accessor: &Accessor<'_>) -> ModelError {
    ModelError::Invalid(format!(
        "accessor {} holds {:?} {:?}, which its use does not allow",
        accessor.index(),
        accessor.dimensions(),
        accessor.data_type()
    ))
}
