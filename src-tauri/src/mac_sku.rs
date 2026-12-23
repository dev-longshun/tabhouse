//! Authentic Apple Silicon Mac official SKU catalog.
//!
//! Every entry represents a real MacBook configuration that Apple actually
//! sells or sold on apple.com (M1/M2/M3/M4/M5 across Base, Pro and Max tiers).
//! CPU cores (`hardwareConcurrency`), unified memory -> W3C `deviceMemory`,
//! Metal GPU chip/family (`UNMASKED_RENDERER_WEBGL`, WebGL2 `MAX_SAMPLES`,
//! WebGPU `atomic-vec2u-min-max`), and default Retina logical screen geometry
//! are bound together as one coherent hardware profile so newly created macOS
//! profiles never produce impossible hardware combinations (such as an Apple M5
//! with 8 CPU cores or 8 GB RAM, or a 14-core Mac with 8 GB RAM).

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

/// Serializable official Apple Silicon Mac SKU summary for UI, REST API, and MCP.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, utoipa::ToSchema)]
pub struct MacSkuInfo {
  pub id: String,
  pub model: String,
  pub chip: String,
  pub gpu_slug: String,
  pub apple_gpu_family: u8,
  pub webgl_max_samples: u32,
  pub hardware_concurrency: u32,
  pub unified_memory_gb: u32,
  pub device_memory: u32,
  pub screen_width: u32,
  pub screen_height: u32,
  pub device_pixel_ratio: u32,
}

/// One official Apple Silicon Mac hardware SKU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacSiliconSku {
  /// Stable SKU identifier persisted in `WayfernConfig::fingerprint`.
  pub id: &'static str,
  /// Official Apple Mac model name.
  pub model: &'static str,
  /// Official Apple Silicon chip name (exact Metal `MTLDevice.name` suffix).
  pub chip: &'static str,
  /// Slug passed to Chromium via `--fingerprint-gpu=<slug>`.
  pub gpu_slug: &'static str,
  /// Metal Apple GPU family number: 7 (M1), 8 (M2), 9 (M3/M4), 10 (M5).
  pub apple_gpu_family: u8,
  /// ANGLE Metal WebGL2 `MAX_SAMPLES`: 4 on Apple7/8 (M1/M2), 8 on Apple9/10 (M3/M4/M5).
  pub webgl_max_samples: u32,
  /// Dawn Metal WebGPU `atomic-vec2u-min-max` feature support (Apple8+Mac2 / Apple9+).
  pub webgpu_atomic_vec2u_min_max: bool,
  /// Official CPU core count (`navigator.hardwareConcurrency`).
  pub hardware_concurrency: u32,
  /// Official Apple unified memory in GiB (e.g. 8, 16, 18, 24, 32, 36, 48, 64).
  pub unified_memory_gb: u32,
  /// Chromium 159 `ApproximatedDeviceMemory` bucket (`navigator.deviceMemory`: 8, 16, or 32).
  pub device_memory: u32,
  /// Default macOS Retina logical screen width in CSS pixels.
  pub screen_width: u32,
  /// Default macOS Retina logical screen height in CSS pixels.
  pub screen_height: u32,
  /// Default Retina backing scale factor (`window.devicePixelRatio`).
  pub device_pixel_ratio: u32,
  /// Relative sampling weight reflecting real-world MacBook population share.
  pub weight: u32,
}

impl MacSiliconSku {
  /// `WEBGL_debug_renderer_info` unmasked vendor on Apple Silicon ANGLE Metal.
  pub const fn webgl_vendor(&self) -> &'static str {
    "Google Inc. (Apple)"
  }

  /// `WEBGL_debug_renderer_info` unmasked renderer on Apple Silicon ANGLE Metal.
  pub fn webgl_renderer(&self) -> String {
    format!(
      "ANGLE (Apple, ANGLE Metal Renderer: {}, Unspecified Version)",
      self.chip
    )
  }
}

/// Exact port of Chromium 159's `ApproximatedDeviceMemory::CalculateAndSetApproximatedDeviceMemory`
/// (desktop limits: clamped to `[2, 32]` GiB, rounded to nearest power of two with ties rounded down).
///
/// For Apple Silicon unified memory options:
/// - `8 GiB` -> `8`
/// - `16 / 18 / 24 GiB` -> `16`
/// - `32 / 36 / 48 / 64 / 96 / 128 GiB` -> `32`
pub const fn approximate_device_memory_gb(physical_gb: u32) -> u32 {
  if physical_gb <= 2 {
    2
  } else if physical_gb <= 6 {
    4
  } else if physical_gb <= 12 {
    8
  } else if physical_gb <= 24 {
    16
  } else {
    32
  }
}

/// Official Apple Silicon MacBook SKUs spanning M1 through M5 (Base, Pro, Max).
pub const MAC_SILICON_SKUS: &[MacSiliconSku] = &[
  // ---- Apple M1 family (Apple7: MAX_SAMPLES=4, no atomic-vec2u-min-max) ----
  MacSiliconSku {
    id: "mba13-m1-8c-8g",
    model: "MacBook Air 13-inch (M1)",
    chip: "Apple M1",
    gpu_slug: "apple-m1",
    apple_gpu_family: 7,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: false,
    hardware_concurrency: 8,
    unified_memory_gb: 8,
    device_memory: 8,
    screen_width: 1440,
    screen_height: 900,
    device_pixel_ratio: 2,
    weight: 5,
  },
  MacSiliconSku {
    id: "mba13-m1-8c-16g",
    model: "MacBook Air 13-inch (M1)",
    chip: "Apple M1",
    gpu_slug: "apple-m1",
    apple_gpu_family: 7,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: false,
    hardware_concurrency: 8,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1440,
    screen_height: 900,
    device_pixel_ratio: 2,
    weight: 5,
  },
  MacSiliconSku {
    id: "mbp14-m1pro-8c-16g",
    model: "MacBook Pro 14-inch (M1 Pro)",
    chip: "Apple M1 Pro",
    gpu_slug: "apple-m1-pro",
    apple_gpu_family: 7,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: false,
    hardware_concurrency: 8,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 3,
  },
  MacSiliconSku {
    id: "mbp14-m1pro-10c-16g",
    model: "MacBook Pro 14-inch (M1 Pro)",
    chip: "Apple M1 Pro",
    gpu_slug: "apple-m1-pro",
    apple_gpu_family: 7,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: false,
    hardware_concurrency: 10,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 4,
  },
  MacSiliconSku {
    id: "mbp16-m1pro-10c-32g",
    model: "MacBook Pro 16-inch (M1 Pro)",
    chip: "Apple M1 Pro",
    gpu_slug: "apple-m1-pro",
    apple_gpu_family: 7,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: false,
    hardware_concurrency: 10,
    unified_memory_gb: 32,
    device_memory: 32,
    screen_width: 1728,
    screen_height: 1117,
    device_pixel_ratio: 2,
    weight: 3,
  },
  MacSiliconSku {
    id: "mbp16-m1max-10c-32g",
    model: "MacBook Pro 16-inch (M1 Max)",
    chip: "Apple M1 Max",
    gpu_slug: "apple-m1-max",
    apple_gpu_family: 7,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: false,
    hardware_concurrency: 10,
    unified_memory_gb: 32,
    device_memory: 32,
    screen_width: 1728,
    screen_height: 1117,
    device_pixel_ratio: 2,
    weight: 2,
  },
  MacSiliconSku {
    id: "mbp16-m1max-10c-64g",
    model: "MacBook Pro 16-inch (M1 Max)",
    chip: "Apple M1 Max",
    gpu_slug: "apple-m1-max",
    apple_gpu_family: 7,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: false,
    hardware_concurrency: 10,
    unified_memory_gb: 64,
    device_memory: 32,
    screen_width: 1728,
    screen_height: 1117,
    device_pixel_ratio: 2,
    weight: 1,
  },
  // ---- Apple M2 family (Apple8+Mac2: MAX_SAMPLES=4, atomic-vec2u-min-max) ----
  MacSiliconSku {
    id: "mba13-m2-8c-8g",
    model: "MacBook Air 13-inch (M2)",
    chip: "Apple M2",
    gpu_slug: "apple-m2",
    apple_gpu_family: 8,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 8,
    unified_memory_gb: 8,
    device_memory: 8,
    screen_width: 1470,
    screen_height: 956,
    device_pixel_ratio: 2,
    weight: 5,
  },
  MacSiliconSku {
    id: "mba13-m2-8c-16g",
    model: "MacBook Air 13-inch (M2)",
    chip: "Apple M2",
    gpu_slug: "apple-m2",
    apple_gpu_family: 8,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 8,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1470,
    screen_height: 956,
    device_pixel_ratio: 2,
    weight: 7,
  },
  MacSiliconSku {
    id: "mba15-m2-8c-16g",
    model: "MacBook Air 15-inch (M2)",
    chip: "Apple M2",
    gpu_slug: "apple-m2",
    apple_gpu_family: 8,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 8,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1710,
    screen_height: 1107,
    device_pixel_ratio: 2,
    weight: 4,
  },
  MacSiliconSku {
    id: "mba13-m2-8c-24g",
    model: "MacBook Air 13-inch (M2)",
    chip: "Apple M2",
    gpu_slug: "apple-m2",
    apple_gpu_family: 8,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 8,
    unified_memory_gb: 24,
    device_memory: 16,
    screen_width: 1470,
    screen_height: 956,
    device_pixel_ratio: 2,
    weight: 2,
  },
  MacSiliconSku {
    id: "mbp14-m2pro-10c-16g",
    model: "MacBook Pro 14-inch (M2 Pro)",
    chip: "Apple M2 Pro",
    gpu_slug: "apple-m2-pro",
    apple_gpu_family: 8,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 10,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 5,
  },
  MacSiliconSku {
    id: "mbp16-m2pro-12c-16g",
    model: "MacBook Pro 16-inch (M2 Pro)",
    chip: "Apple M2 Pro",
    gpu_slug: "apple-m2-pro",
    apple_gpu_family: 8,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 12,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1728,
    screen_height: 1117,
    device_pixel_ratio: 2,
    weight: 4,
  },
  MacSiliconSku {
    id: "mbp16-m2pro-12c-32g",
    model: "MacBook Pro 16-inch (M2 Pro)",
    chip: "Apple M2 Pro",
    gpu_slug: "apple-m2-pro",
    apple_gpu_family: 8,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 12,
    unified_memory_gb: 32,
    device_memory: 32,
    screen_width: 1728,
    screen_height: 1117,
    device_pixel_ratio: 2,
    weight: 4,
  },
  MacSiliconSku {
    id: "mbp16-m2max-12c-32g",
    model: "MacBook Pro 16-inch (M2 Max)",
    chip: "Apple M2 Max",
    gpu_slug: "apple-m2-max",
    apple_gpu_family: 8,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 12,
    unified_memory_gb: 32,
    device_memory: 32,
    screen_width: 1728,
    screen_height: 1117,
    device_pixel_ratio: 2,
    weight: 2,
  },
  MacSiliconSku {
    id: "mbp16-m2max-12c-64g",
    model: "MacBook Pro 16-inch (M2 Max)",
    chip: "Apple M2 Max",
    gpu_slug: "apple-m2-max",
    apple_gpu_family: 8,
    webgl_max_samples: 4,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 12,
    unified_memory_gb: 64,
    device_memory: 32,
    screen_width: 1728,
    screen_height: 1117,
    device_pixel_ratio: 2,
    weight: 1,
  },
  // ---- Apple M3 family (Apple9: MAX_SAMPLES=8, atomic-vec2u-min-max) ----
  MacSiliconSku {
    id: "mba13-m3-8c-8g",
    model: "MacBook Air 13-inch (M3)",
    chip: "Apple M3",
    gpu_slug: "apple-m3",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 8,
    unified_memory_gb: 8,
    device_memory: 8,
    screen_width: 1470,
    screen_height: 956,
    device_pixel_ratio: 2,
    weight: 4,
  },
  MacSiliconSku {
    id: "mba13-m3-8c-16g",
    model: "MacBook Air 13-inch (M3)",
    chip: "Apple M3",
    gpu_slug: "apple-m3",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 8,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1470,
    screen_height: 956,
    device_pixel_ratio: 2,
    weight: 8,
  },
  MacSiliconSku {
    id: "mba15-m3-8c-16g",
    model: "MacBook Air 15-inch (M3)",
    chip: "Apple M3",
    gpu_slug: "apple-m3",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 8,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1710,
    screen_height: 1107,
    device_pixel_ratio: 2,
    weight: 5,
  },
  MacSiliconSku {
    id: "mbp14-m3-8c-16g",
    model: "MacBook Pro 14-inch (M3)",
    chip: "Apple M3",
    gpu_slug: "apple-m3",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 8,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 4,
  },
  MacSiliconSku {
    id: "mba13-m3-8c-24g",
    model: "MacBook Air 13-inch (M3)",
    chip: "Apple M3",
    gpu_slug: "apple-m3",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 8,
    unified_memory_gb: 24,
    device_memory: 16,
    screen_width: 1470,
    screen_height: 956,
    device_pixel_ratio: 2,
    weight: 3,
  },
  MacSiliconSku {
    id: "mbp14-m3pro-11c-18g",
    model: "MacBook Pro 14-inch (M3 Pro)",
    chip: "Apple M3 Pro",
    gpu_slug: "apple-m3-pro",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 11,
    unified_memory_gb: 18,
    device_memory: 16,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 5,
  },
  MacSiliconSku {
    id: "mbp14-m3pro-12c-18g",
    model: "MacBook Pro 14-inch (M3 Pro)",
    chip: "Apple M3 Pro",
    gpu_slug: "apple-m3-pro",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 12,
    unified_memory_gb: 18,
    device_memory: 16,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 4,
  },
  MacSiliconSku {
    id: "mbp16-m3pro-12c-36g",
    model: "MacBook Pro 16-inch (M3 Pro)",
    chip: "Apple M3 Pro",
    gpu_slug: "apple-m3-pro",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 12,
    unified_memory_gb: 36,
    device_memory: 32,
    screen_width: 1728,
    screen_height: 1117,
    device_pixel_ratio: 2,
    weight: 4,
  },
  MacSiliconSku {
    id: "mbp14-m3max-14c-36g",
    model: "MacBook Pro 14-inch (M3 Max)",
    chip: "Apple M3 Max",
    gpu_slug: "apple-m3-max",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 14,
    unified_memory_gb: 36,
    device_memory: 32,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 2,
  },
  MacSiliconSku {
    id: "mbp16-m3max-16c-48g",
    model: "MacBook Pro 16-inch (M3 Max)",
    chip: "Apple M3 Max",
    gpu_slug: "apple-m3-max",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 16,
    unified_memory_gb: 48,
    device_memory: 32,
    screen_width: 1728,
    screen_height: 1117,
    device_pixel_ratio: 2,
    weight: 2,
  },
  // ---- Apple M4 family (Apple9: MAX_SAMPLES=8, atomic-vec2u-min-max) ----
  MacSiliconSku {
    id: "mba13-m4-10c-16g",
    model: "MacBook Air 13-inch (M4)",
    chip: "Apple M4",
    gpu_slug: "apple-m4",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 10,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1470,
    screen_height: 956,
    device_pixel_ratio: 2,
    weight: 9,
  },
  MacSiliconSku {
    id: "mba15-m4-10c-16g",
    model: "MacBook Air 15-inch (M4)",
    chip: "Apple M4",
    gpu_slug: "apple-m4",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 10,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1710,
    screen_height: 1107,
    device_pixel_ratio: 2,
    weight: 6,
  },
  MacSiliconSku {
    id: "mba13-m4-10c-24g",
    model: "MacBook Air 13-inch (M4)",
    chip: "Apple M4",
    gpu_slug: "apple-m4",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 10,
    unified_memory_gb: 24,
    device_memory: 16,
    screen_width: 1470,
    screen_height: 956,
    device_pixel_ratio: 2,
    weight: 5,
  },
  MacSiliconSku {
    id: "mbp14-m4-10c-16g",
    model: "MacBook Pro 14-inch (M4)",
    chip: "Apple M4",
    gpu_slug: "apple-m4",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 10,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 6,
  },
  MacSiliconSku {
    id: "mbp14-m4-10c-32g",
    model: "MacBook Pro 14-inch (M4)",
    chip: "Apple M4",
    gpu_slug: "apple-m4",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 10,
    unified_memory_gb: 32,
    device_memory: 32,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 3,
  },
  MacSiliconSku {
    id: "mbp14-m4pro-12c-24g",
    model: "MacBook Pro 14-inch (M4 Pro)",
    chip: "Apple M4 Pro",
    gpu_slug: "apple-m4-pro",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 12,
    unified_memory_gb: 24,
    device_memory: 16,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 6,
  },
  MacSiliconSku {
    id: "mbp14-m4pro-14c-24g",
    model: "MacBook Pro 14-inch (M4 Pro)",
    chip: "Apple M4 Pro",
    gpu_slug: "apple-m4-pro",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 14,
    unified_memory_gb: 24,
    device_memory: 16,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 5,
  },
  MacSiliconSku {
    id: "mbp16-m4pro-14c-48g",
    model: "MacBook Pro 16-inch (M4 Pro)",
    chip: "Apple M4 Pro",
    gpu_slug: "apple-m4-pro",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 14,
    unified_memory_gb: 48,
    device_memory: 32,
    screen_width: 1728,
    screen_height: 1117,
    device_pixel_ratio: 2,
    weight: 4,
  },
  MacSiliconSku {
    id: "mbp14-m4max-14c-36g",
    model: "MacBook Pro 14-inch (M4 Max)",
    chip: "Apple M4 Max",
    gpu_slug: "apple-m4-max",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 14,
    unified_memory_gb: 36,
    device_memory: 32,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 2,
  },
  MacSiliconSku {
    id: "mbp16-m4max-16c-48g",
    model: "MacBook Pro 16-inch (M4 Max)",
    chip: "Apple M4 Max",
    gpu_slug: "apple-m4-max",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 16,
    unified_memory_gb: 48,
    device_memory: 32,
    screen_width: 1728,
    screen_height: 1117,
    device_pixel_ratio: 2,
    weight: 2,
  },
  MacSiliconSku {
    id: "mbp16-m4max-16c-64g",
    model: "MacBook Pro 16-inch (M4 Max)",
    chip: "Apple M4 Max",
    gpu_slug: "apple-m4-max",
    apple_gpu_family: 9,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 16,
    unified_memory_gb: 64,
    device_memory: 32,
    screen_width: 1728,
    screen_height: 1117,
    device_pixel_ratio: 2,
    weight: 1,
  },
  // ---- Apple M5 family (Apple10: MAX_SAMPLES=8, atomic-vec2u-min-max) ----
  MacSiliconSku {
    id: "mba13-m5-10c-16g",
    model: "MacBook Air 13-inch (M5)",
    chip: "Apple M5",
    gpu_slug: "apple-m5",
    apple_gpu_family: 10,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 10,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1470,
    screen_height: 956,
    device_pixel_ratio: 2,
    weight: 9,
  },
  MacSiliconSku {
    id: "mba15-m5-10c-16g",
    model: "MacBook Air 15-inch (M5)",
    chip: "Apple M5",
    gpu_slug: "apple-m5",
    apple_gpu_family: 10,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 10,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1710,
    screen_height: 1107,
    device_pixel_ratio: 2,
    weight: 5,
  },
  MacSiliconSku {
    id: "mba13-m5-10c-24g",
    model: "MacBook Air 13-inch (M5)",
    chip: "Apple M5",
    gpu_slug: "apple-m5",
    apple_gpu_family: 10,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 10,
    unified_memory_gb: 24,
    device_memory: 16,
    screen_width: 1470,
    screen_height: 956,
    device_pixel_ratio: 2,
    weight: 5,
  },
  MacSiliconSku {
    id: "mbp14-m5-10c-16g",
    model: "MacBook Pro 14-inch (M5)",
    chip: "Apple M5",
    gpu_slug: "apple-m5",
    apple_gpu_family: 10,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 10,
    unified_memory_gb: 16,
    device_memory: 16,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 6,
  },
  MacSiliconSku {
    id: "mbp14-m5-10c-32g",
    model: "MacBook Pro 14-inch (M5)",
    chip: "Apple M5",
    gpu_slug: "apple-m5",
    apple_gpu_family: 10,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 10,
    unified_memory_gb: 32,
    device_memory: 32,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 3,
  },
  MacSiliconSku {
    id: "mbp14-m5pro-15c-24g",
    model: "MacBook Pro 14-inch (M5 Pro)",
    chip: "Apple M5 Pro",
    gpu_slug: "apple-m5-pro",
    apple_gpu_family: 10,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 15,
    unified_memory_gb: 24,
    device_memory: 16,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 4,
  },
  MacSiliconSku {
    id: "mbp16-m5pro-18c-48g",
    model: "MacBook Pro 16-inch (M5 Pro)",
    chip: "Apple M5 Pro",
    gpu_slug: "apple-m5-pro",
    apple_gpu_family: 10,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 18,
    unified_memory_gb: 48,
    device_memory: 32,
    screen_width: 1728,
    screen_height: 1117,
    device_pixel_ratio: 2,
    weight: 3,
  },
  MacSiliconSku {
    id: "mbp14-m5max-18c-36g",
    model: "MacBook Pro 14-inch (M5 Max)",
    chip: "Apple M5 Max",
    gpu_slug: "apple-m5-max",
    apple_gpu_family: 10,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 18,
    unified_memory_gb: 36,
    device_memory: 32,
    screen_width: 1512,
    screen_height: 982,
    device_pixel_ratio: 2,
    weight: 2,
  },
  MacSiliconSku {
    id: "mbp16-m5max-18c-64g",
    model: "MacBook Pro 16-inch (M5 Max)",
    chip: "Apple M5 Max",
    gpu_slug: "apple-m5-max",
    apple_gpu_family: 10,
    webgl_max_samples: 8,
    webgpu_atomic_vec2u_min_max: true,
    hardware_concurrency: 18,
    unified_memory_gb: 64,
    device_memory: 32,
    screen_width: 1728,
    screen_height: 1117,
    device_pixel_ratio: 2,
    weight: 1,
  },
];

/// SplitMix32-style finalizer so sequential seeds distribute evenly across SKU weights.
const fn mix_seed(mut x: u32) -> u32 {
  x = x.wrapping_add(0x9e37_79b9);
  x = (x ^ (x >> 16)).wrapping_mul(0x85eb_ca6b);
  x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
  x ^ (x >> 16)
}

/// Deterministically picks an authentic Apple Silicon Mac SKU using weighted selection.
pub fn select_mac_sku_for_seed(seed: u32) -> &'static MacSiliconSku {
  let total_weight: u32 = MAC_SILICON_SKUS.iter().map(|s| s.weight).sum();
  debug_assert!(total_weight > 0);
  let mut cursor = mix_seed(seed) % total_weight;
  for sku in MAC_SILICON_SKUS {
    if cursor < sku.weight {
      return sku;
    }
    cursor -= sku.weight;
  }
  &MAC_SILICON_SKUS[0]
}

/// Finds a SKU by its persisted `hardwareSku` id.
pub fn find_mac_sku(id: &str) -> Option<&'static MacSiliconSku> {
  let id = id.trim();
  MAC_SILICON_SKUS
    .iter()
    .find(|sku| sku.id.eq_ignore_ascii_case(id))
}

/// Returns the full catalog of authentic Apple Silicon Mac SKUs.
pub fn list_mac_skus() -> Vec<MacSkuInfo> {
  MAC_SILICON_SKUS
    .iter()
    .map(|sku| MacSkuInfo {
      id: sku.id.to_string(),
      model: sku.model.to_string(),
      chip: sku.chip.to_string(),
      gpu_slug: sku.gpu_slug.to_string(),
      apple_gpu_family: sku.apple_gpu_family,
      webgl_max_samples: sku.webgl_max_samples,
      hardware_concurrency: sku.hardware_concurrency,
      unified_memory_gb: sku.unified_memory_gb,
      device_memory: sku.device_memory,
      screen_width: sku.screen_width,
      screen_height: sku.screen_height,
      device_pixel_ratio: sku.device_pixel_ratio,
    })
    .collect()
}

/// Deterministically picks an authentic Apple Silicon Mac SKU different from
/// `exclude_id` (when given) for explicit SKU re-rolls.
pub fn select_mac_sku_excluding(seed: u32, exclude_id: Option<&str>) -> &'static MacSiliconSku {
  let Some(excluded) = exclude_id.map(str::trim).filter(|s| !s.is_empty()) else {
    return select_mac_sku_for_seed(seed);
  };
  let total_weight: u32 = MAC_SILICON_SKUS
    .iter()
    .filter(|s| !s.id.eq_ignore_ascii_case(excluded))
    .map(|s| s.weight)
    .sum();
  if total_weight == 0 {
    return select_mac_sku_for_seed(seed);
  }
  let mut cursor = mix_seed(seed) % total_weight;
  for sku in MAC_SILICON_SKUS {
    if sku.id.eq_ignore_ascii_case(excluded) {
      continue;
    }
    if cursor < sku.weight {
      return sku;
    }
    cursor -= sku.weight;
  }
  select_mac_sku_for_seed(seed)
}

/// Writes all linked hardware, Retina screen workspace, and optional font mask
/// fields of `sku` into a fingerprint JSON object.
pub fn apply_sku_to_device(device: &mut Map<String, Value>, sku: &MacSiliconSku, seed: u32) {
  let (avail_top, avail_height) = mac_screen_workspace_for_seed(sku, seed);
  let optional_font_mask = select_optional_font_mask_for_seed(seed);
  device.insert("hardwareSku".into(), json!(sku.id));
  device.insert("hardwareModel".into(), json!(sku.model));
  device.insert("hardwareChip".into(), json!(sku.chip));
  device.insert("gpuProfile".into(), json!(sku.gpu_slug));
  device.insert(
    "hardwareConcurrency".into(),
    json!(sku.hardware_concurrency),
  );
  device.insert("unifiedMemoryGb".into(), json!(sku.unified_memory_gb));
  device.insert("deviceMemory".into(), json!(sku.device_memory));
  device.insert("webglVendor".into(), json!(sku.webgl_vendor()));
  device.insert("webglRenderer".into(), json!(sku.webgl_renderer()));
  device.insert("webglMaxSamples".into(), json!(sku.webgl_max_samples));
  device.insert("screenWidth".into(), json!(sku.screen_width));
  device.insert("screenHeight".into(), json!(sku.screen_height));
  device.insert("screenAvailWidth".into(), json!(sku.screen_width));
  device.insert("screenAvailTop".into(), json!(avail_top));
  device.insert("screenAvailHeight".into(), json!(avail_height));
  device.insert("devicePixelRatio".into(), json!(sku.device_pixel_ratio));
  device.insert("optionalFontMask".into(), json!(optional_font_mask));
}

/// Removes spoofed hardware/screen/font fields from a fingerprint JSON object
/// when switching a profile into high-risk pure (native hardware) mode.
pub fn clear_sku_from_device(device: &mut Map<String, Value>) {
  for key in [
    "hardwareSku",
    "hardwareModel",
    "hardwareChip",
    "gpuProfile",
    "hardwareConcurrency",
    "unifiedMemoryGb",
    "deviceMemory",
    "webglVendor",
    "webglRenderer",
    "webglMaxSamples",
    "screenWidth",
    "screenHeight",
    "screenAvailWidth",
    "screenAvailTop",
    "screenAvailHeight",
    "devicePixelRatio",
    "optionalFontMask",
  ] {
    device.remove(key);
  }
}

/// Validates a `--fingerprint-gpu` slug against the Apple Silicon SKU catalog.
pub fn is_known_gpu_slug(slug: &str) -> bool {
  MAC_SILICON_SKUS
    .iter()
    .any(|sku| sku.gpu_slug.eq_ignore_ascii_case(slug))
}

/// Authentic macOS workspace insets `(avail_top, avail_height)` for a MacBook SKU.
///
/// - Non-notch 13" M1 Air (`1440x900`) uses a 25 px menu bar; notch MacBooks
///   (`1470x956`, `1512x982`, `1710x1107`, `1728x1117`) use a 37 px menu bar.
/// - Bottom Dock height is drawn deterministically from common macOS Dock
///   settings (`0` auto-hide, `56` compact, `66` default, `74` large) so
///   `availHeight` is always strictly less than `screenHeight`.
pub fn mac_screen_workspace_for_seed(sku: &MacSiliconSku, seed: u32) -> (u32, u32) {
  const DOCK_HEIGHTS: [u32; 4] = [0, 56, 66, 74];
  let avail_top = if sku.screen_width == 1440 && sku.screen_height == 900 {
    25
  } else {
    37
  };
  let dock_height = DOCK_HEIGHTS[(mix_seed(seed ^ 0x51a7_3c19) as usize) % DOCK_HEIGHTS.len()];
  let avail_height = sku.screen_height.saturating_sub(avail_top + dock_height);
  (avail_top, avail_height)
}

/// Deterministically picks a 6-bit Apple MobileAsset optional-font visibility
/// mask (`0..=63`) for a macOS profile.
///
/// Each bit corresponds to one on-demand downloadable CJK MobileAsset font pack
/// (`/System/Library/AssetsV2/com_apple_MobileAsset_Font*`):
/// - bit 0: Simplified Chinese book/editorial optional pack
/// - bit 1: Simplified Chinese display/calligraphy optional pack
/// - bit 2: Traditional Chinese book/editorial optional pack
/// - bit 3: Traditional Chinese display/calligraphy optional pack
/// - bit 4: Japanese optional pack
/// - bit 5: Korean optional pack
///
/// Mandatory macOS system and supplemental fonts are never affected by this mask.
pub fn select_optional_font_mask_for_seed(seed: u32) -> u32 {
  // Realistic macOS optional font combinations (clean English Mac, single-region
  // CJK packs, multi-region packs, and full MobileAsset installs).
  const REALISTIC_MASKS: [u32; 16] = [
    0x00, // clean English/Western macOS (no extra CJK MobileAsset packs)
    0x01, // SC book
    0x03, // SC full
    0x04, // TC book
    0x0C, // TC full
    0x05, // SC+TC book
    0x0F, // SC+TC full
    0x10, // JP
    0x11, // SC book + JP
    0x13, // SC full + JP
    0x20, // KR
    0x23, // SC full + KR
    0x30, // JP + KR
    0x33, // SC + JP + KR
    0x35, // SC/TC book + JP + KR
    0x3F, // all 6 optional MobileAsset packs
  ];
  REALISTIC_MASKS[(mix_seed(seed ^ 0x9e37_79b9) as usize) % REALISTIC_MASKS.len()]
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::collections::HashSet;

  #[test]
  fn catalog_has_unique_ids_and_valid_invariants() {
    let mut ids = HashSet::new();
    let mut chips = HashSet::new();
    for sku in MAC_SILICON_SKUS {
      assert!(ids.insert(sku.id), "duplicate SKU id: {}", sku.id);
      assert!(sku.weight > 0, "zero weight on {}", sku.id);
      assert!(
        sku
          .gpu_slug
          .chars()
          .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
        "invalid gpu_slug: {}",
        sku.gpu_slug
      );
      assert_eq!(
        sku.device_memory,
        approximate_device_memory_gb(sku.unified_memory_gb),
        "deviceMemory mismatch on {}",
        sku.id
      );
      assert!(matches!(sku.device_memory, 8 | 16 | 32));
      assert_eq!(
        sku.webgl_max_samples,
        if sku.apple_gpu_family <= 8 { 4 } else { 8 },
        "MAX_SAMPLES mismatch on {}",
        sku.id
      );
      assert_eq!(
        sku.webgpu_atomic_vec2u_min_max,
        sku.apple_gpu_family >= 8,
        "WebGPU atomic-vec2u-min-max mismatch on {}",
        sku.id
      );
      assert_eq!(sku.device_pixel_ratio, 2);
      assert!(sku.screen_width >= 1440 && sku.screen_height >= 900);
      chips.insert(sku.chip);
    }

    // All 5 generations x 3 tiers (Base, Pro, Max) = 15 official Apple Silicon GPUs.
    assert_eq!(chips.len(), 15);
    for expected in [
      "Apple M1",
      "Apple M1 Pro",
      "Apple M1 Max",
      "Apple M2",
      "Apple M2 Pro",
      "Apple M2 Max",
      "Apple M3",
      "Apple M3 Pro",
      "Apple M3 Max",
      "Apple M4",
      "Apple M4 Pro",
      "Apple M4 Max",
      "Apple M5",
      "Apple M5 Pro",
      "Apple M5 Max",
    ] {
      assert!(chips.contains(expected), "missing chip {expected}");
    }
  }

  #[test]
  fn catalog_forbids_impossible_apple_configurations() {
    for sku in MAC_SILICON_SKUS {
      // M4/M5 laptops start at 10 CPU cores and 16 GB unified memory.
      if sku.chip.starts_with("Apple M4") || sku.chip.starts_with("Apple M5") {
        assert!(
          sku.hardware_concurrency >= 10,
          "M4/M5 cannot have <10 cores: {}",
          sku.id
        );
        assert!(
          sku.unified_memory_gb >= 16 && sku.device_memory >= 16,
          "M4/M5 cannot have 8 GB RAM: {}",
          sku.id
        );
      }
      // Pro chips never shipped with 8 GB RAM.
      if sku.chip.ends_with("Pro") {
        assert!(
          sku.unified_memory_gb >= 16 && sku.device_memory >= 16,
          "Pro chip cannot have 8 GB RAM: {}",
          sku.id
        );
      }
      // Max chips start at 32 GB+ RAM (deviceMemory == 32).
      if sku.chip.ends_with("Max") {
        assert!(
          sku.unified_memory_gb >= 32 && sku.device_memory == 32,
          "Max chip cannot have <32 GB RAM: {}",
          sku.id
        );
      }
      // 14+ core Apple Silicon Macs never shipped with 8 GB RAM.
      if sku.hardware_concurrency >= 14 {
        assert!(
          sku.device_memory >= 16,
          "14+ core Mac cannot have 8 GB RAM: {}",
          sku.id
        );
      }
    }
  }

  #[test]
  fn weighted_selection_covers_entire_catalog_deterministically() {
    let mut seen = HashSet::new();
    for seed in 1..=2000 {
      let a = select_mac_sku_for_seed(seed);
      let b = select_mac_sku_for_seed(seed);
      assert_eq!(a.id, b.id);
      seen.insert(a.id);
    }
    assert_eq!(
      seen.len(),
      MAC_SILICON_SKUS.len(),
      "every SKU must be reachable"
    );
  }

  #[test]
  fn approximate_device_memory_matches_chromium_159_spec() {
    assert_eq!(approximate_device_memory_gb(2), 2);
    assert_eq!(approximate_device_memory_gb(4), 4);
    assert_eq!(approximate_device_memory_gb(8), 8);
    assert_eq!(approximate_device_memory_gb(16), 16);
    assert_eq!(approximate_device_memory_gb(18), 16);
    assert_eq!(approximate_device_memory_gb(24), 16);
    assert_eq!(approximate_device_memory_gb(32), 32);
    assert_eq!(approximate_device_memory_gb(36), 32);
    assert_eq!(approximate_device_memory_gb(48), 32);
    assert_eq!(approximate_device_memory_gb(64), 32);
    assert_eq!(approximate_device_memory_gb(128), 32);
  }

  #[test]
  fn screen_workspace_and_optional_font_mask_are_deterministic_and_valid() {
    let mut seen_masks = HashSet::new();
    let mut seen_docks = HashSet::new();
    for seed in 1..=500 {
      let sku = select_mac_sku_for_seed(seed);
      let (avail_top, avail_height) = mac_screen_workspace_for_seed(sku, seed);
      assert_eq!(
        (avail_top, avail_height),
        mac_screen_workspace_for_seed(sku, seed)
      );
      if sku.screen_width == 1440 && sku.screen_height == 900 {
        assert_eq!(avail_top, 25);
      } else {
        assert_eq!(avail_top, 37);
      }
      assert!(avail_height < sku.screen_height);
      assert!(avail_top + avail_height <= sku.screen_height);
      seen_docks.insert(sku.screen_height - avail_top - avail_height);

      let mask = select_optional_font_mask_for_seed(seed);
      assert_eq!(mask, select_optional_font_mask_for_seed(seed));
      assert!(mask <= 0x3F);
      seen_masks.insert(mask);
    }
    assert_eq!(seen_docks.len(), 4);
    assert_eq!(seen_masks.len(), 16);
  }
}
