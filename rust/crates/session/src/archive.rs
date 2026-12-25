//! Transfer only the selected entry from a retained archive. These
//! queries are independent of source editing and composition revisions.
use super::{
    Reply,
    commands::{index, text},
};
use postext_engine::{
    Error, Result,
    vdt::compact::{self, Frame, Limits, OwnedFrame},
};
use serde_json::{Value, json};

#[derive(Default)]
pub(super) struct Archive {
    generation: u32,
    current: Option<OwnedFrame>,
}

pub(super) fn error(e: compact::Error) -> Error {
    match e {
        compact::Error::Limit(what) => Error::Limit(what),
        other => Error::Archive(other.to_string()),
    }
}

fn info(frame: &Frame<'_>, archive: u32) -> Reply {
    let v = frame.info();
    Reply::json(json!({
        "archive":archive,"version":v.version,"checksum":v.checksum,
        "pages":frame.page_count(),"blocks":frame.block_count(),
        "byteLength":v.bytes,"stringCount":v.strings,"f64Count":v.floats,
        "deltaIntCount":v.delta_integers,
    }))
}

impl Archive {
    pub(super) fn open(&mut self, data: &[u8]) -> Result<Reply> {
        let generation = self.generation.checked_add(1).ok_or(Error::Limit("archive generations"))?;
        if data.len() > Limits::default().bytes {
            return Err(Error::Limit("frame bytes"));
        }
        // Never keep a reference to the writable request buffer.
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(data.len()).map_err(|_| Error::Limit("archive allocation"))?;
        bytes.extend_from_slice(data);
        let candidate = OwnedFrame::open(bytes).map_err(error)?;
        let frame = candidate.view();
        if !frame.has_document_arrays() {
            return Err(Error::Archive("compact document requires pages and blocks arrays".into()));
        }
        let response = info(&frame, generation);
        self.current = Some(candidate);
        self.generation = generation;
        Ok(response)
    }

    pub(super) fn request(&mut self, op: &str, command: &Value) -> Result<Reply> {
        let archive = index(command, "archive")? as u32;
        let active = self
            .current
            .as_ref()
            .filter(|_| archive == self.generation)
            .ok_or_else(|| Error::Archive("unknown or expired compact archive".into()))?;
        let frame = active.view();
        let value = match op {
            "compactInfo" => return Ok(info(&frame, archive)),
            "compactPage" => frame.page(index(command, "page")?),
            "compactBlock" => frame.block(index(command, "block")?),
            "compactField" => frame.field(text(command, "field")?),
            "compactDocument" => return Ok(Reply::binary(active.canonical_bytes().map_err(error)?.to_vec())),
            "closeCompact" => {
                self.current = None;
                return Ok(Reply::json(Value::Null));
            }
            _ => return Err(Error::Unsupported("unknown compact operation".into())),
        }
        .map_err(error)?
        .ok_or_else(|| Error::Archive("missing compact entry".into()))?;
        Ok(Reply::binary(compact::encode(&value).map_err(error)?))
    }
}
