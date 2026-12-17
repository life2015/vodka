//! Validate the two embedded HDR passes with their private constants. The
//! translator's generic stub has no b13/space50. Keep it unchanged so its
//! source fingerprint and all existing translations remain reusable.
use super::{ROOT_CBV_SPACE, SAMPLER_SPACE, USER_DATA_SPACE, root_flags, root_signature};
use crate::tonemap;
use larp_shader::HwStage;
use larp_shader::emit::{HostShader, SLOT_SHIFTS, SLOT_TABLES, host::Host};
use windows::Win32::Graphics::Direct3D12::*;

fn embedded(hash: &str, ps: &HostShader) -> bool {
    ps.stage == HwStage::Ps
        && tonemap::PROGRAMS
            .iter()
            .any(|&(id, blob)| id == hash && ps.dxil == blob)
}

/// The generated vertex stub consumes no resources. For the embedded
/// pixels use the same constants, table lists, shifts and static samplers
/// that a draw uses. Never promote a translation just because its hash
/// matches a potential replacement.
pub fn check_offline_pixel(
    h: &Host,
    hash: &str,
    vs: &HostShader,
    ps: &HostShader,
) -> Result<(), String> {
    if !embedded(hash, ps) {
        return h.pipeline(vs, ps).map(drop);
    }
    let vis = D3D12_SHADER_VISIBILITY_PIXEL;
    let constants = |reg, space, count| D3D12_ROOT_PARAMETER1 {
        ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
        Anonymous: D3D12_ROOT_PARAMETER1_0 {
            Constants: D3D12_ROOT_CONSTANTS {
                ShaderRegister: reg,
                RegisterSpace: space,
                Num32BitValues: count,
            },
        },
        ShaderVisibility: vis,
    };
    let mut params = vec![
        constants(tonemap::REGISTER, tonemap::SPACE, tonemap::WORDS as u32),
        constants(0, USER_DATA_SPACE, ps.user_data_dwords()),
    ];
    let tables = D3D12_DESCRIPTOR_RANGE1 {
        RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
        NumDescriptors: 1,
        BaseShaderRegister: SLOT_TABLES.into(),
        RegisterSpace: ROOT_CBV_SPACE,
        Flags: D3D12_DESCRIPTOR_RANGE_FLAG_DATA_STATIC_WHILE_SET_AT_EXECUTE,
        OffsetInDescriptorsFromTableStart: 0,
    };
    if ps.root_srvs.contains(&SLOT_TABLES) {
        params.push(D3D12_ROOT_PARAMETER1 {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER1_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE1 {
                    NumDescriptorRanges: 1,
                    pDescriptorRanges: &tables,
                },
            },
            ShaderVisibility: vis,
        });
    }
    if ps.root_srvs.contains(&SLOT_SHIFTS) {
        params.push(D3D12_ROOT_PARAMETER1 {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_SRV,
            Anonymous: D3D12_ROOT_PARAMETER1_0 {
                Descriptor: D3D12_ROOT_DESCRIPTOR1 {
                    ShaderRegister: SLOT_SHIFTS.into(),
                    RegisterSpace: ROOT_CBV_SPACE,
                    Flags: D3D12_ROOT_DESCRIPTOR_FLAG_DATA_VOLATILE,
                },
            },
            ShaderVisibility: vis,
        });
    }
    let samplers = ps
        .static_samplers
        .iter()
        .enumerate()
        .map(|(n, s)| D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER(s.filter as i32),
            AddressU: D3D12_TEXTURE_ADDRESS_MODE(s.address[0] as i32),
            AddressV: D3D12_TEXTURE_ADDRESS_MODE(s.address[1] as i32),
            AddressW: D3D12_TEXTURE_ADDRESS_MODE(s.address[2] as i32),
            MipLODBias: s.mip_lod_bias,
            MaxAnisotropy: s.max_anisotropy,
            ComparisonFunc: D3D12_COMPARISON_FUNC(s.comparison as i32),
            BorderColor: D3D12_STATIC_BORDER_COLOR(s.border as i32),
            MinLOD: s.min_lod,
            MaxLOD: s.max_lod,
            ShaderRegister: n as u32,
            RegisterSpace: SAMPLER_SPACE,
            ShaderVisibility: vis,
        })
        .collect::<Vec<_>>();
    let flags = root_flags(false, false, true, true, false);
    let (root, _) =
        root_signature(&h.device, &params, &samplers, flags).map_err(|e| e.to_string())?;
    h.pipeline_with(&root, &vs.dxil, &ps.dxil).map(drop)
}

#[cfg(all(test, windows, feature = "native-hdr"))]
mod tests {
    use super::*;
    use larp_shader::RootType;
    use larp_shader::emit::{StaticSampler, UserData, host};

    #[test]
    fn only_the_actual_embedded_pixel_gets_a_grade_binding() {
        let mut ps = host::stub_ps();
        for &(hash, code) in tonemap::PROGRAMS {
            ps.dxil = code.to_vec();
            assert!(embedded(hash, &ps));
            assert!(!embedded("0000000000000000", &ps));
            ps.stage = HwStage::Vs;
            assert!(!embedded(hash, &ps));
            ps.stage = HwStage::Ps;
            ps.dxil[20] ^= 1;
            assert!(!embedded(hash, &ps));
        }
    }

    #[test]
    #[ignore = "needs a D3D12 device with SM 6.6 and native 16-bit types"]
    fn check_every_embedded_pso_on_device() {
        let h = Host::new().unwrap();
        let mut ps = host::stub_ps();
        ps.user_data.push(UserData {
            index: 11,
            slot: 0,
            root: RootType::Table,
            dword: 0,
        });
        ps.root_srvs = vec![SLOT_TABLES, SLOT_SHIFTS];
        let sampler = StaticSampler {
            filter: 0,
            address: [3; 3],
            mip_lod_bias: 0.0,
            max_anisotropy: 1,
            comparison: 8,
            border: 0,
            min_lod: 0.0,
            max_lod: f32::MAX,
        };
        assert_eq!(tonemap::PROGRAMS.len(), 14);
        for &(hash, code) in tonemap::PROGRAMS {
            ps.dxil = code.to_vec();
            ps.static_samplers = vec![sampler; if tonemap::PQ.contains(&hash) { 1 } else { 3 }];
            let vs = host::stub_vs(&ps).unwrap();
            check_offline_pixel(&h, hash, &vs, &ps).unwrap_or_else(|e| panic!("{hash}: {e}"));
        }
    }
}
