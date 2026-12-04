use crate::{Circuit, Complex, Control, Device, Error};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticCode {
    MissingGround,
    Disconnected,
    Floating,
    ContradictorySource,
    RedundantSource,
    Singular,
    Numerical,
    ResourceLimit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub message: String,
}

#[derive(Clone, Copy)]
pub(crate) enum Topology {
    Dc,
    Ac,
}

pub fn diagnose(circuit: &Circuit) -> Vec<Diagnostic> {
    diagnose_with_control(circuit, &Control::default()).unwrap_or_default()
}

pub fn diagnose_with_control(
    circuit: &Circuit,
    control: &Control,
) -> Result<Vec<Diagnostic>, Error> {
    control.check()?;
    let mut findings = topology(circuit, Topology::Dc, None);
    if findings.is_empty()
        && let Err(error) = crate::analysis::diagnostic_solve(circuit, control)
    {
        let code = match error {
            Error::Singular { .. } => DiagnosticCode::Singular,
            Error::Limit(_) => DiagnosticCode::ResourceLimit,
            Error::Cancelled => return Err(Error::Cancelled),
            _ => DiagnosticCode::Numerical,
        };
        findings.push(Diagnostic {
            code,
            message: error.to_string(),
        });
    }
    control.check()?;
    Ok(findings)
}

pub(crate) fn topology(
    circuit: &Circuit,
    mode: Topology,
    override_source: Option<(usize, f64)>,
) -> Vec<Diagnostic> {
    let mut findings = Vec::new();
    if !circuit.ground_present {
        findings.push(Diagnostic {
            code: DiagnosticCode::MissingGround,
            message: "missing reference node 0 (or gnd)".into(),
        });
    }
    let mut physical = vec![vec![]; circuit.nodes.len()];
    let mut conductive = physical.clone();
    let mut voltage_edges = vec![vec![]; circuit.nodes.len()];
    for (index, component) in circuit.components.iter().enumerate() {
        let a = component.positive;
        let b = component.negative;
        physical[a].push(b);
        physical[b].push(a);
        let carries_reference = match component.device {
            Device::Current(_) => false,
            Device::Capacitor(_) => matches!(mode, Topology::Ac),
            _ => true,
        };
        if carries_reference {
            conductive[a].push(b);
            conductive[b].push(a);
        }
        let voltage = match (component.device, mode) {
            (Device::Voltage(source), Topology::Dc) => Some(Complex::real(
                override_source
                    .filter(|&(device, _)| device == index)
                    .map_or(source.dc, |(_, value)| value),
            )),
            (Device::Voltage(source), Topology::Ac) => Some(source.ac),
            (Device::Inductor(_), Topology::Dc) => Some(Complex::ZERO),
            _ => None,
        };
        if let Some(voltage) = voltage {
            voltage_edges[a].push((b, -voltage, index));
            voltage_edges[b].push((a, voltage, index));
        }
    }
    if circuit.ground_present {
        add_islands(
            circuit,
            &physical,
            DiagnosticCode::Disconnected,
            "disconnected from ground",
            &mut findings,
        );
        add_islands(
            circuit,
            &conductive,
            DiagnosticCode::Floating,
            "floating voltage reference",
            &mut findings,
        );
    }
    let mut potentials = vec![None; circuit.nodes.len()];
    let mut tree_edges = vec![false; circuit.components.len()];
    let mut checked = tree_edges.clone();
    let mut queue = VecDeque::new();
    for start in 0..potentials.len() {
        if potentials[start].is_some() {
            continue;
        }
        potentials[start] = Some(Complex::ZERO);
        queue.push_back(start);
        while let Some(node) = queue.pop_front() {
            let from = potentials[node].unwrap_or(Complex::ZERO);
            for &(other, change, element) in &voltage_edges[node] {
                let proposed = from + change;
                if let Some(existing) = potentials[other] {
                    if tree_edges[element] || checked[element] {
                        continue;
                    }
                    checked[element] = true;
                    let delta = (proposed - existing).norm();
                    let roundoff = 64.0
                        * f64::EPSILON
                        * proposed
                            .norm()
                            .max(existing.norm())
                            .max(from.norm())
                            .max(change.norm());
                    let (code, description) = if delta > roundoff {
                        (
                            DiagnosticCode::ContradictorySource,
                            "contradictory ideal voltage loop",
                        )
                    } else {
                        (
                            DiagnosticCode::RedundantSource,
                            "redundant ideal voltage loop (singular branch currents)",
                        )
                    };
                    findings.push(Diagnostic {
                        code,
                        message: format!(
                            "{description} involving {}",
                            circuit.components[element].name
                        ),
                    });
                } else {
                    tree_edges[element] = true;
                    potentials[other] = Some(proposed);
                    queue.push_back(other);
                }
            }
        }
    }
    findings
}

fn add_islands(
    circuit: &Circuit,
    edges: &[Vec<usize>],
    code: DiagnosticCode,
    description: &str,
    findings: &mut Vec<Diagnostic>,
) {
    let mut seen = vec![false; edges.len()];
    let mut queue = VecDeque::new();
    for start in 0..edges.len() {
        if seen[start] {
            continue;
        }
        let mut names = Vec::new();
        let mut count = 0;
        seen[start] = true;
        queue.push_back(start);
        while let Some(node) = queue.pop_front() {
            count += 1;
            if start != 0 && names.len() < 5 {
                names.push(circuit.nodes[node].as_str());
            }
            for &next in &edges[node] {
                if !seen[next] {
                    seen[next] = true;
                    queue.push_back(next);
                }
            }
        }
        if start != 0 {
            let suffix = if count > names.len() {
                format!(" (+{} more)", count - names.len())
            } else {
                String::new()
            };
            findings.push(Diagnostic {
                code,
                message: format!("{description}: {}{suffix}", names.join(", ")),
            });
        }
    }
}
