//! Scelta del backend geometrico: Manifold con fallback BSP per singola operazione, oppure solo BSP.

use forma_diag::{Diagnostic, SourceFile};
use forma_eval::KernelFactory;
#[cfg(feature = "manifold")]
use forma_kernel::FallbackMeshKernel;
use forma_kernel::GeometryKernel;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KernelChoice {
    /// Manifold con fallback BSP per singola operazione; solo BSP se Manifold non è disponibile.
    #[default]
    Auto,
    /// Solo Manifold, senza fallback (errore se non disponibile o se un'operazione fallisce).
    Manifold,
    /// Solo BSP.
    Fallback,
}

impl KernelChoice {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "manifold" => Some(Self::Manifold),
            "fallback" | "bsp" => Some(Self::Fallback),
            _ => None,
        }
    }
}

/// Backend usato da `auto` in questa build (per `forma version`).
pub fn default_kernel_name() -> &'static str {
    if cfg!(feature = "manifold") {
        "manifold-wasm+bsp-fallback"
    } else {
        "fallback-bsp-rust"
    }
}

pub(crate) fn kernel_factory(choice: KernelChoice) -> Result<KernelFactory, String> {
    match choice {
        KernelChoice::Fallback => Ok(KernelFactory::default()),

        #[cfg(feature = "manifold")]
        KernelChoice::Auto => Ok(match forma_kernel_manifold::probe() {
            Ok(()) => KernelFactory::new(|| -> Box<dyn GeometryKernel> {
                match forma_kernel_manifold::ManifoldKernel::new() {
                    Ok(k) => Box::new(k),
                    Err(_) => Box::new(FallbackMeshKernel::new()),
                }
            }),
            Err(_) => KernelFactory::default(),
        }),

        #[cfg(feature = "manifold")]
        KernelChoice::Manifold => {
            forma_kernel_manifold::probe()
                .map_err(|e| format!("Manifold backend unavailable: {e}"))?;
            Ok(KernelFactory::new(|| -> Box<dyn GeometryKernel> {
                match forma_kernel_manifold::ManifoldKernel::new() {
                    Ok(k) => Box::new(k.with_fallback(false)),
                    Err(_) => Box::new(FallbackMeshKernel::new()),
                }
            }))
        }

        #[cfg(not(feature = "manifold"))]
        KernelChoice::Auto => Ok(KernelFactory::default()),

        #[cfg(not(feature = "manifold"))]
        KernelChoice::Manifold => {
            Err("Manifold backend not compiled in (enable the `manifold` feature)".to_string())
        }
    }
}

/// Segnala nel report quante operazioni sono ricadute da Manifold sul BSP.
pub(crate) fn note_kernel(
    sf: &SourceFile,
    name: &str,
    kernel: &dyn GeometryKernel,
    out: &mut Vec<Diagnostic>,
) {
    let st = kernel.stats();
    if st.fallback_ops > 0 {
        out.push(Diagnostic::new(
            "I9901",
            format!(
                "`{name}`: {} operation(s) fell back from Manifold to the BSP kernel ({} ran on Manifold)",
                st.fallback_ops, st.manifold_ops
            ),
            sf.span(0, 0),
        ));
    }
    if st.dropped_components > 0 {
        out.push(Diagnostic::new(
            "W9903",
            format!(
                "`{name}`: {} disconnected fragment(s) smaller than one grid cell (volume < cell^3) were dropped from a field solid; use a finer `cell` or `quality` if they were intended",
                st.dropped_components
            ),
            sf.span(0, 0),
        ));
    }
}
