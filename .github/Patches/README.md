# Patch inventory

Patch files in this directory are build inputs. Before changing or removing one, check its references in the build workflows and confirm the upstream base still matches.

| Patch | Source / base recorded in the patch or workflow | Current use |
| --- | --- | --- |
| `0001-gki-fixup.patch` | `topnotchfreaks/kernel_patches`; workflow downloads the selected revision | Main GKI/CLO, GKICA, and Gemink build workflows. |
| `0001-scripts-sign-builds.patch` | Maintained in this repository | Main GKI/CLO, GKICA, and Gemink build workflows. |
| `bbrv3/bbrv3-plb-gki-clo-5_15.patch` | WildKernels BBRv3/PLB backport, merged from the GKI and CLO ports | Main GKI/CLO, GKICA, and Gemink build workflows. |
| `rtmutex/rtmutex-remove-waiter-use-waiter-task-cve-2026-43499.patch` | Upstream Linux stable fix; patch title identifies CVE-2026-43499 | Main GKI/CLO, GKICA, and Gemink build workflows. |
| `ksun-add-more-managers-support-cryomod.patch` | KernelSU-Next multi-manager base, customized for Cryo (trusts KSUN, pershoot, KowSU, MamboSU, KernelSU, ReSukiSU, SukiSU-Nova, FinaSU; downstream ioctl compat incl. dynamic manager hand-over, signature-priority crowning with negative cache, hard cap of one manager) | KSU manager setup in all three build workflows. |
| `ksu-official-multi-manager.patch` | KernelSU Official multi-manager support, maintained in this repository | KSU manager setup in all three build workflows. | 
| `zram-lz4kd.patch` | LZ4KD encoder/decoder and crypto wrapper ported from `topnotchfreaks/kernel_msm-5.15` branch `zepharo`; verified to apply to both the `google` and `codelinaro` bases | Gemink build workflow (ZRAM/ZSMALLOC built in, default compressor lz4kd). |
| `topaz-charge-thermal-guard.patch` | Cryo thermal charging guard for the Topaz NOPMI charger stack (pd_policy_manager, nopmi_chg_jeita); verified to apply to the `GKICA` branch sources | Not referenced by the current build workflows: the charger drivers are modules and every workflow builds only `Image`, so the patched `.ko` files must be built and installed separately. Not compile-tested, not tested on hardware. |
| `ds28e16-halt-after-3-reset-failures.patch` | Local DS28E16 reset handling change | Not referenced by the current build workflows. Confirm its intended source and target before wiring it into a build. |

## Maintenance

- Keep the base revision and upstream URL in the patch header or in this table when updating a patch.
- Search all `.github/workflows` files for the patch filename before renaming or deleting it.
- The build workflows currently fetch some patches from repository branches at runtime. Keep those URLs and their branch names aligned with the intended build branch.
- Two KowSU SUSFS patches are retained for different KowSU revisions; do not treat them as interchangeable without checking the matching manager source.
