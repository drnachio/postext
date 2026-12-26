//! Verovio, compiled to WebAssembly, inside an interpreter. The module sees
//! no files, clock or network of the machine: what it opens is the data
//! that it carries itself.
use std::collections::BTreeMap;
use std::io::Cursor;
use wasmi::{
    Caller, CompilationMode, Config, Engine, Error, Extern, ExternType, Instance, Linker, Memory, Module, Store, Val,
};

type Trap<T> = Result<T, Error>;

/// Names in the module of the functions called from here.
mod export {
    pub const MEMORY: &str = "w";
    pub const START: &str = "x";
    pub const TOOLKIT: &str = "A";
    pub const OPTIONS: &str = "la";
    pub const LOAD: &str = "Z";
    pub const PAGES: &str = "U";
    pub const SVG: &str = "ga";
    pub const MEI: &str = "Q";
    pub const LOG: &str = "P";
    pub const ALLOCATE: &str = "na";
    pub const FREE: &str = "oa";
}

/// First number given to an open file, after the standard streams.
const FIRST: usize = 3;
const BAD_FILE: i32 = 8;
const NO_FILE: i32 = -44;
const NOT_A_TERMINAL: i32 = -59;
/// Room for the notes of one orchestral movement, and an end for a score
/// that would take all the memory of the machine.
const MEMORY: usize = 2 << 30;

struct Open {
    start: usize,
    len: usize,
    at: usize,
}

#[derive(Default)]
struct State {
    /// Address and length of the files that the module carries.
    files: BTreeMap<String, (usize, usize)>,
    open: Vec<Option<Open>>,
    ticks: u64,
}

fn range(memory: &[u8], at: usize, len: usize) -> Trap<std::ops::Range<usize>> {
    let end = at.checked_add(len).filter(|end| *end <= memory.len());
    end.map(|end| at..end).ok_or_else(|| Error::new("address out of the memory"))
}

fn word(memory: &[u8], at: usize) -> Trap<usize> {
    let bytes = &memory[range(memory, at, 4)?];
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
}

fn put(memory: &mut [u8], at: usize, bytes: &[u8]) -> Trap<()> {
    let to = range(memory, at, bytes.len())?;
    memory[to].copy_from_slice(bytes);
    Ok(())
}

fn string(memory: &[u8], at: usize) -> Trap<String> {
    let rest = memory.get(at..).unwrap_or_default();
    let len = rest.iter().position(|b| *b == 0).ok_or_else(|| Error::new("text without an end"))?;
    Ok(String::from_utf8_lossy(&rest[..len]).into_owned())
}

/// Address and length of each part of a scattered read or write.
fn parts(memory: &[u8], at: usize, count: usize) -> Trap<Vec<(usize, usize)>> {
    (0..count).map(|k| Ok((word(memory, at + 8 * k)?, word(memory, at + 8 * k + 4)?))).collect()
}

impl State {
    fn file(&mut self, number: usize) -> Option<&mut Open> {
        self.open.get_mut(number.checked_sub(FIRST)?)?.as_mut()
    }

    fn open(&mut self, path: &str) -> i32 {
        let path = format!("/{}", path.trim_matches('/'));
        let Some(&(start, len)) = self.files.get(&path) else { return NO_FILE };
        let free = self.open.iter().position(Option::is_none).unwrap_or(self.open.len());
        let file = Some(Open { start, len, at: 0 });
        match self.open.get_mut(free) {
            Some(slot) => *slot = file,
            None => self.open.push(file),
        }
        (free + FIRST) as i32
    }
}

/// One function that the module asks of its host, by its name there.
fn import(name: &str, mut caller: Caller<'_, State>, args: &[Val], results: &mut [Val]) -> Trap<()> {
    let memory = caller.get_export(export::MEMORY).and_then(Extern::into_memory);
    let memory = memory.ok_or_else(|| Error::new("module without a memory"))?;
    let wide = |n: usize| match args.get(n) {
        Some(Val::I32(v)) => i64::from(*v as u32),
        Some(Val::I64(v)) => *v,
        _ => 0,
    };
    let arg = |n: usize| wide(n) as usize;
    let (m, state) = memory.data_and_store_mut(&mut caller);
    let mut out = Val::I32(0);
    match name {
        // Files.
        "v" => {
            let mut at = arg(0);
            while word(m, at)? != 0 {
                let name = string(m, word(m, at)?)?;
                state.files.insert(name, (word(m, at + 8)?, word(m, at + 4)?));
                at += 12;
            }
        }
        "f" => out = Val::I32(state.open(&string(m, arg(1))?)),
        "t" => {
            if let Some(file) = state.file(arg(0)) {
                let mut read = 0;
                for (to, len) in parts(m, arg(1), arg(2))? {
                    let len = len.min(file.len.saturating_sub(file.at));
                    let from = range(m, file.start + file.at, len)?;
                    let to = range(m, to, len)?.start;
                    m.copy_within(from, to);
                    file.at += len;
                    read += len;
                }
                put(m, arg(3), &(read as u32).to_le_bytes())?;
            } else {
                out = Val::I32(BAD_FILE);
            }
        }
        "h" => {
            if let Some(file) = state.file(arg(0)) {
                let base = [0, file.at, file.len].get(arg(2)).copied().unwrap_or(0);
                file.at = (base as i64).saturating_add(wide(1)).max(0) as usize;
                put(m, arg(3), &(file.at as u64).to_le_bytes())?;
            } else {
                out = Val::I32(BAD_FILE);
            }
        }
        "g" => {
            // Messages for a terminal. The toolkit keeps its own log.
            let written: usize = parts(m, arg(1), arg(2))?.iter().map(|part| part.1).sum();
            put(m, arg(3), &(written as u32).to_le_bytes())?;
        }
        "c" => {
            if let Some(slot) = arg(0).checked_sub(FIRST).and_then(|n| state.open.get_mut(n)) {
                *slot = None;
            }
        }
        "i" => out = Val::I32(NOT_A_TERMINAL),
        // Console, control of files, list of a folder and time zone.
        "b" | "e" | "n" | "s" => {}
        // The date is a constant and the clock counts its own readings, so
        // that a score is always drawn the same.
        "j" => out = Val::F64(0f64.into()),
        "l" => {
            state.ticks += 1_000;
            put(m, arg(2), &state.ticks.to_le_bytes())?;
        }
        "o" => put(m, arg(1), &[0; 44])?,
        "p" => out = Val::I64(0),
        "k" => {
            let to = range(m, arg(0), arg(1))?;
            m[to].fill(7);
        }
        // No variables of the environment.
        "q" => {}
        "r" => {
            put(m, arg(0), &[0; 4])?;
            put(m, arg(1), &[0; 4])?;
        }
        "u" => {
            let (have, need) = (m.len(), arg(0));
            let more = need.max(have + have / 5).min(MEMORY.max(need)).div_ceil(PAGE).saturating_sub(have / PAGE);
            out = Val::I32((need <= MEMORY && memory.grow(&mut caller, more as u64).is_ok()).into());
        }
        "d" => return Err(Error::new(format!("failed check: {}", string(m, arg(0))?))),
        _ => return Err(Error::new("stopped")),
    }
    if let Some(result) = results.first_mut() {
        *result = out;
    }
    Ok(())
}

const PAGE: usize = 65_536;

/// The module, without its compression.
pub(super) struct Verovio(Vec<u8>);

impl Verovio {
    /// Reads a module compressed with Brotli.
    pub fn new(compressed: &[u8]) -> Result<Self, String> {
        let mut bytes = Vec::new();
        brotli_decompressor::BrotliDecompress(&mut Cursor::new(compressed), &mut bytes).map_err(|e| e.to_string())?;
        Ok(Self(bytes))
    }

    /// Starts an engraver with an interpreter of its own. Those of several
    /// threads would wait for each other at every call in a shared one.
    pub fn toolkit(&self) -> Result<Toolkit, String> {
        self.start().map_err(|e| e.to_string())
    }

    fn start(&self) -> Trap<Toolkit> {
        let mut config = Config::default();
        // Most of the module reads notations that a document does not have.
        config.compilation_mode(CompilationMode::Lazy);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, &self.0)?;
        let mut linker = Linker::new(&engine);
        for item in module.imports() {
            let ExternType::Func(kind) = item.ty() else {
                return Err(Error::new(format!("unknown import {}", item.name())));
            };
            let name: Box<str> = item.name().into();
            linker.func_new(item.module(), item.name(), kind.clone(), move |caller, args, results| {
                import(&name, caller, args, results)
            })?;
        }
        let mut store = Store::new(&engine, State::default());
        let instance = linker.instantiate_and_start(&mut store, &module)?;
        let memory = instance.get_memory(&store, export::MEMORY);
        let memory = memory.ok_or_else(|| Error::new("module without a memory"))?;
        let mut toolkit = Toolkit { store, instance, memory, handle: 0 };
        toolkit.call(export::START, &[])?;
        toolkit.handle = toolkit.call(export::TOOLKIT, &[])?;
        Ok(toolkit)
    }
}

/// An engraver with its settings and the score loaded last. After an error
/// its memory is not to be trusted: start another.
pub(super) struct Toolkit {
    store: Store<State>,
    instance: Instance,
    memory: Memory,
    handle: i32,
}

impl Toolkit {
    fn call(&mut self, name: &str, args: &[i32]) -> Trap<i32> {
        let f = self.instance.get_func(&self.store, name);
        let f = f.ok_or_else(|| Error::new(format!("module without {name}")))?;
        let args: Vec<_> = args.iter().map(|v| Val::I32(*v)).collect();
        let mut results = vec![Val::I32(0); f.ty(&self.store).results().len()];
        f.call(&mut self.store, &args, &mut results)?;
        Ok(results.first().and_then(Val::i32).unwrap_or(0))
    }

    /// Calls a method that takes a text.
    fn give(&mut self, name: &str, text: &str) -> Trap<i32> {
        let size = i32::try_from(text.len() + 1).map_err(|_| Error::new("text too long"))?;
        let at = self.call(export::ALLOCATE, &[size])?;
        let start = at as u32 as usize;
        let memory = self.memory.data_mut(&mut self.store);
        put(memory, start, text.as_bytes())?;
        put(memory, start + text.len(), &[0])?;
        let result = self.call(name, &[self.handle, at])?;
        self.call(export::FREE, &[at])?;
        Ok(result)
    }

    fn text(&self, at: i32) -> Trap<String> {
        string(self.memory.data(&self.store), at as u32 as usize)
    }

    pub fn set_options(&mut self, json: &str) -> Trap<()> {
        self.give(export::OPTIONS, json).map(drop)
    }

    /// Whether the notation was read.
    pub fn load(&mut self, source: &str) -> Trap<bool> {
        Ok(self.give(export::LOAD, source)? != 0)
    }

    pub fn pages(&mut self) -> Trap<i32> {
        self.call(export::PAGES, &[self.handle])
    }

    /// The drawing of a page, counted from one.
    pub fn svg(&mut self, page: i32) -> Trap<String> {
        let at = self.call(export::SVG, &[self.handle, page, 0])?;
        self.text(at)
    }

    /// The score loaded last as MEI.
    pub fn mei(&mut self) -> Trap<String> {
        let at = self.give(export::MEI, "{}")?;
        self.text(at)
    }

    pub fn log(&mut self) -> Trap<String> {
        let at = self.call(export::LOG, &[self.handle])?;
        self.text(at)
    }
}
