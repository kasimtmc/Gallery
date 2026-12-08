//! What a video is, for the labels the viewer shows over it ("Dolby Vision", "HDR10", "4K60"): its dynamic range,
//! its size and its frame rate, as the platform read them from the file.

/// A video's dynamic range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hdr {
    Sdr,
    Hlg,
    Hdr10,
    Hdr10Plus,
    DolbyVision,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoFormat {
    pub hdr: Hdr,
    pub width: u32,
    pub height: u32,
    /// Frames per second, 0 when unknown.
    pub fps: f32,
}

impl VideoFormat {
    /// The platform's line: `kind\twidth\theight\tfps` (kind: `dv`, `hdr10+`, `hdr10`, `hlg`, `sdr`).
    pub fn parse(text: &str) -> Option<VideoFormat> {
        let mut f = text.trim().split('\t');
        let hdr = match f.next()? {
            "dv" => Hdr::DolbyVision,
            "hdr10+" => Hdr::Hdr10Plus,
            "hdr10" => Hdr::Hdr10,
            "hlg" => Hdr::Hlg,
            _ => Hdr::Sdr,
        };
        let width = f.next()?.parse().ok()?;
        let height = f.next()?.parse().ok()?;
        let fps = f.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        Some(VideoFormat { hdr, width, height, fps })
    }

    /// Its dynamic range's label, none for SDR.
    pub fn hdr_label(&self) -> Option<&'static str> {
        match self.hdr {
            Hdr::Sdr => None,
            Hdr::Hlg => Some("HLG"),
            Hdr::Hdr10 => Some("HDR10"),
            Hdr::Hdr10Plus => Some("HDR10+"),
            Hdr::DolbyVision => Some("Dolby Vision"),
        }
    }

    /// Its size and rate as cameras write them ("4K60", "1080p30", "8K24"): by the shorter side, the rate rounded;
    /// none under 720 lines.
    pub fn quality_label(&self) -> Option<String> {
        let short = self.width.min(self.height);
        let size = match short {
            s if s >= 4320 => "8K",
            s if s >= 2160 => "4K",
            s if s >= 1440 => "1440p",
            s if s >= 1080 => "1080p",
            s if s >= 720 => "720p",
            _ => return None,
        };
        let fps = self.fps.round() as u32;
        Some(if fps > 0 { format!("{size}{fps}") } else { size.to_string() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_of_a_phone_video() {
        let v = VideoFormat::parse("dv\t3840\t2160\t29.97").unwrap();
        assert_eq!(v.hdr_label(), Some("Dolby Vision"));
        assert_eq!(v.quality_label().as_deref(), Some("4K30"));
        // a portrait video is measured by its shorter side too
        let p = VideoFormat::parse("sdr\t1080\t1920\t60").unwrap();
        assert_eq!(p.hdr_label(), None);
        assert_eq!(p.quality_label().as_deref(), Some("1080p60"));
        assert_eq!(VideoFormat::parse("hlg\t7680\t4320\t0").unwrap().quality_label().as_deref(), Some("8K"));
        assert_eq!(VideoFormat::parse("sdr\t640\t480\t30").unwrap().quality_label(), None);
        assert!(VideoFormat::parse("garbage").is_none());
    }
}
