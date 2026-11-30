use std::fmt;

use serde::{Deserialize, Serialize};

/// Sinc resampling filter algorithm used for sample rate conversion in `libswresample`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ResamplingFilter {
    /// Kaiser windowed sinc filter (libswresample default).
    #[default]
    Kaiser,
    /// Blackman-Nuttall windowed sinc filter (>98 dB stopband attenuation).
    BlackmanNuttall,
    /// Cubic spline polynomial interpolation (lightweight, non-sinc).
    Cubic,
    /// SoX Resampler library engine (when enabled in FFmpeg).
    Soxr,
}

impl ResamplingFilter {
    pub const ALL: [ResamplingFilter; 4] = [
        ResamplingFilter::Kaiser,
        ResamplingFilter::BlackmanNuttall,
        ResamplingFilter::Cubic,
        ResamplingFilter::Soxr,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Kaiser => "Kaiser Windowed Sinc (Default)",
            Self::BlackmanNuttall => "Blackman-Nuttall Windowed Sinc",
            Self::Cubic => "Cubic Polynomial (Fast)",
            Self::Soxr => "SoX Resampler (soxr)",
        }
    }
}

impl fmt::Display for ResamplingFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label())
    }
}

/// Sinc filter length / precision controlling transition band steepness and aliasing rejection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ResamplingQuality {
    /// 16 filter taps / 16-bit precision.
    Fast,
    /// 32 filter taps / 20-bit precision (libswresample default).
    #[default]
    Standard,
    /// 64 filter taps / 28-bit precision.
    High,
    /// 128 filter taps / 32-bit precision.
    Ultra,
}

impl ResamplingQuality {
    pub const ALL: [ResamplingQuality; 4] = [
        ResamplingQuality::Fast,
        ResamplingQuality::Standard,
        ResamplingQuality::High,
        ResamplingQuality::Ultra,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Fast => "Fast (16 taps)",
            Self::Standard => "Standard (32 taps - Default)",
            Self::High => "High Quality (64 taps)",
            Self::Ultra => "Audiophile / Ultra (128 taps)",
        }
    }

    /// Label formatted appropriately for the given resampling filter algorithm.
    pub fn label_for_filter(&self, filter: ResamplingFilter) -> &'static str {
        if filter == ResamplingFilter::Soxr {
            match self {
                Self::Fast => "Fast (16-bit precision)",
                Self::Standard => "Standard (20-bit precision - Default)",
                Self::High => "High Quality (28-bit precision)",
                Self::Ultra => "Audiophile / Ultra (32-bit precision)",
            }
        } else {
            self.label()
        }
    }
}

impl fmt::Display for ResamplingQuality {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label())
    }
}

fn default_linear_interp() -> bool {
    true
}

/// Configuration preferences for `libswresample` audio sample rate conversion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResamplingConfig {
    #[serde(default)]
    pub filter: ResamplingFilter,
    #[serde(default)]
    pub quality: ResamplingQuality,
    #[serde(default = "default_linear_interp")]
    pub linear_interp: bool,
}

impl Default for ResamplingConfig {
    fn default() -> Self {
        Self {
            filter: ResamplingFilter::default(),
            quality: ResamplingQuality::default(),
            linear_interp: default_linear_interp(),
        }
    }
}

impl ResamplingConfig {
    /// Builds an FFmpeg AVOptions dictionary to pass into `ResamplerContext::get_with`.
    #[cfg(feature = "ffmpeg")]
    pub(crate) fn to_dictionary(&self) -> ffmpeg_next::Dictionary<'static> {
        let mut dict = ffmpeg_next::Dictionary::new();
        match self.filter {
            ResamplingFilter::Soxr => {
                dict.set("resampler", "soxr");
                let precision = match self.quality {
                    ResamplingQuality::Fast => "16",
                    ResamplingQuality::Standard => "20",
                    ResamplingQuality::High => "28",
                    ResamplingQuality::Ultra => "32",
                };
                dict.set("precision", precision);
            }
            swr_filter => {
                dict.set("resampler", "swr");
                let filter_name = match swr_filter {
                    ResamplingFilter::Kaiser => "kaiser",
                    ResamplingFilter::BlackmanNuttall => "blackman_nuttall",
                    ResamplingFilter::Cubic => "cubic",
                    ResamplingFilter::Soxr => unreachable!(),
                };
                dict.set("filter_type", filter_name);

                let filter_size = match self.quality {
                    ResamplingQuality::Fast => "16",
                    ResamplingQuality::Standard => "32",
                    ResamplingQuality::High => "64",
                    ResamplingQuality::Ultra => "128",
                };
                dict.set("filter_size", filter_size);
                dict.set("linear_interp", if self.linear_interp { "1" } else { "0" });
            }
        }
        dict
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resampling_config_defaults() {
        let default_cfg = ResamplingConfig::default();
        assert_eq!(default_cfg.filter, ResamplingFilter::Kaiser);
        assert_eq!(default_cfg.quality, ResamplingQuality::Standard);
        assert!(default_cfg.linear_interp);
    }

    #[cfg(feature = "ffmpeg")]
    #[test]
    fn test_resampling_configuration_and_dictionary() {
        let default_cfg = ResamplingConfig::default();
        assert_eq!(default_cfg.filter, ResamplingFilter::Kaiser);
        assert_eq!(default_cfg.quality, ResamplingQuality::Standard);
        assert!(default_cfg.linear_interp);

        for filter in ResamplingFilter::ALL {
            for quality in ResamplingQuality::ALL {
                let cfg = ResamplingConfig {
                    filter,
                    quality,
                    linear_interp: true,
                };
                let _dict = cfg.to_dictionary();
            }
        }
    }

    #[cfg(feature = "ffmpeg")]
    #[test]
    fn test_resampler_context_creation_with_filters() {
        let _ = ffmpeg_next::init();
        use ffmpeg_next::ChannelLayout;
        use ffmpeg_next::format::Sample;
        use ffmpeg_next::format::sample::Type as SampleType;
        use ffmpeg_next::software::resampling::context::Context as ResamplerContext;

        let src_format = Sample::I16(SampleType::Packed);
        let src_layout = ChannelLayout::STEREO;
        let src_rate = 44100;
        let dst_format = Sample::F32(SampleType::Packed);
        let dst_layout = ChannelLayout::STEREO;
        let dst_rate = 48000;

        let filters = [
            ResamplingFilter::Kaiser,
            ResamplingFilter::BlackmanNuttall,
            ResamplingFilter::Cubic,
        ];

        for filter in filters {
            let cfg = ResamplingConfig {
                filter,
                quality: ResamplingQuality::High,
                linear_interp: true,
            };
            let res = ResamplerContext::get_with(
                src_format,
                src_layout,
                src_rate,
                dst_format,
                dst_layout,
                dst_rate,
                cfg.to_dictionary(),
            );
            assert!(res.is_ok(), "Failed for filter {filter:?}: {:?}", res.err());
        }
    }
}
