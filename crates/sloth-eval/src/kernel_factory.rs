// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Fabbrica di kernel geometrici: un kernel nuovo per ogni artefatto.

use sloth_kernel::GeometryKernel;
use sloth_kernel_manifold::ManifoldKernel;
use std::sync::Arc;

/// Crea un kernel nuovo per ogni artefatto. È `Clone + Send + Sync`, quindi `EvalOptions`
/// resta condivisibile tra i thread rayon di `--jobs`.
#[derive(Clone)]
pub struct KernelFactory(Arc<dyn Fn() -> Box<dyn GeometryKernel> + Send + Sync>);

impl KernelFactory {
    pub fn new(f: impl Fn() -> Box<dyn GeometryKernel> + Send + Sync + 'static) -> Self {
        Self(Arc::new(f))
    }

    pub fn create(&self) -> Box<dyn GeometryKernel> {
        (self.0)()
    }
}

impl Default for KernelFactory {
    /// Kernel Manifold WASM predefinito.
    fn default() -> Self {
        Self::new(|| {
            let kernel =
                ManifoldKernel::new().expect("failed to initialize default ManifoldKernel");
            Box::new(kernel)
        })
    }
}

impl std::fmt::Debug for KernelFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KernelFactory(..)")
    }
}
