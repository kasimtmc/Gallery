//! The models the tools use: their files (in a folder of the app's), what each must be, and a session of each made
//! once and kept (loading one takes a while).

use crate::{Error, environment};
use ort::session::Session;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Model {
    /// Background removal (BiRefNet lite at 512 × 512, studioludens/birefnet-lite-512; MIT). The 1024 export peaked
    /// at 7.3 GB (a phone's app is killed past ~6 GB); this one at ~2 GB.
    BiRefNetLite,
    /// Tap to select: the image's encoder (MobileSAM, MIT / Apache-2.0).
    SamEncoder,
    /// Tap to select: the points' decoder.
    SamDecoder,
    /// Object removal (big-lama, smile-forge/big-lama-onnx; Apache-2.0): any size, multiples of 8.
    Lama,
}

impl Model {
    pub const ALL: [Model; 4] = [Model::BiRefNetLite, Model::SamEncoder, Model::SamDecoder, Model::Lama];

    pub fn file(self) -> &'static str {
        match self {
            Model::BiRefNetLite => "birefnet_lite_512_fp32.onnx",
            Model::SamEncoder => "mobile_sam_encoder.onnx",
            Model::SamDecoder => "mobile_sam_decoder.onnx",
            Model::Lama => "big_lama.onnx",
        }
    }

    pub fn size(self) -> u64 {
        match self {
            Model::BiRefNetLite => 191_877_254,
            Model::SamEncoder => 28_157_093,
            Model::SamDecoder => 16_501_323,
            Model::Lama => 208_851_664,
        }
    }

    pub fn sha256(self) -> &'static str {
        match self {
            Model::BiRefNetLite => "1cb0fb360dadd15af77c639085d77a9df67db0c64315560c3de005f676345ac2",
            Model::SamEncoder => "580f5fb648ea1062c0aabc26217aed56921985f03f0cbbd852bba81d760cc749",
            Model::SamDecoder => "93915fc7c993ab9d59ab8c9ccd3bce37f7509c81ab4150a74abd4d2abbd8570d",
            Model::Lama => "ef85edd865769c03c753b5faa066be713a46a9c80c8f77954c67c0bb3a4ba2ff",
        }
    }
}

/// The folder the models are in.
#[derive(Clone, Debug)]
pub struct Models {
    dir: PathBuf,
}

type Sessions = Mutex<HashMap<PathBuf, Arc<Mutex<Session>>>>;

impl Models {
    pub fn at(dir: PathBuf) -> Models {
        Models { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn path(&self, m: Model) -> PathBuf {
        self.dir.join(m.file())
    }

    /// There, of the right size (its hash is checked when it is downloaded).
    pub fn present(&self, m: Model) -> bool {
        std::fs::metadata(self.path(m)).is_ok_and(|md| md.len() == m.size())
    }

    pub fn all_present(&self) -> bool {
        Model::ALL.iter().all(|m| self.present(*m))
    }

    /// The model's session (made the first time).
    pub fn session(&self, m: Model) -> Result<Arc<Mutex<Session>>, Error> {
        if !self.present(m) {
            return Err(format!("model missing: {}", m.file()).into());
        }
        static SESSIONS: OnceLock<Sessions> = OnceLock::new();
        let path = self.path(m);
        let mut all = SESSIONS.get_or_init(Default::default).lock().unwrap();
        if let Some(s) = all.get(&path) {
            return Ok(s.clone());
        }
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
        let session = Session::builder(environment()?)
            .map_err(|e| e.to_string())?
            .with_intra_threads(threads)
            .map_err(|e| e.to_string())?
            // Memory back to the system after each run (a phone's app is killed past ~6 GB): no CPU arena keeping
            // what a run used, no memory pattern reserving it ahead.
            .with_execution_providers([ort::ep::CPU::default().with_arena_allocator(false).build()])
            .map_err(|e| e.to_string())?
            .with_memory_pattern(false)
            .map_err(|e| e.to_string())?
            .commit_from_file(&path)
            .map_err(|e| e.to_string())?;
        let s = Arc::new(Mutex::new(session));
        all.insert(path, s.clone());
        Ok(s)
    }
}
