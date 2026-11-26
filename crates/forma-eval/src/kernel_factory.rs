//! Fabbrica di kernel geometrici: un kernel nuovo per ogni artefatto.

use forma_kernel::{FallbackMeshKernel, GeometryKernel};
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
    /// Kernel BSP puro Rust.
    fn default() -> Self {
        Self::new(|| Box::new(FallbackMeshKernel::new()))
    }
}

impl std::fmt::Debug for KernelFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KernelFactory(..)")
    }
}
