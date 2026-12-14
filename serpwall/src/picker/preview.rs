//! In-card video preview: ffmpeg decodes, we only upload frames. The process
//! exists only while something is playing.

use crate::thumbs::Spec;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};

pub struct Preview {
    child: Child,
    pub id: String,
}

impl Preview {
    pub fn start(
        id: &str,
        path: &Path,
        spec: Spec,
        frame: impl Fn(Vec<u8>) -> bool + Send + 'static,
    ) -> Option<Self> {
        let (w, h) = (spec.w, spec.h);
        let filter =
            format!("fps=30,scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}");
        let format = if spec.compact { "rgb565le" } else { "rgba" };
        let mut child = Command::new("ffmpeg")
            .args(["-v", "error", "-nostdin", "-re", "-stream_loop", "-1", "-i"])
            .arg(path)
            .args(["-an", "-vf", &filter, "-pix_fmt", format, "-f", "rawvideo", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        let mut out = child.stdout.take()?;
        std::thread::spawn(move || {
            let mut buf = vec![0; spec.bytes()];
            while out.read_exact(&mut buf).is_ok() && frame(buf.clone()) {}
        });
        Some(Self { child, id: id.into() })
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
