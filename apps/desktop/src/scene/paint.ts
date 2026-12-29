import {
  type CanvasTexture,
  Color,
  MeshStandardMaterial,
  type MeshStandardMaterialParameters,
  type WebGLProgramParametersWithUniforms,
} from 'three';

const LAMPLIGHT = new Color('#ffb469');

/**
 * The one material for everything solid. Each corner knows how much lamplight reaches it (see
 * `Kit.build`), and `glow` turns the lamp up and down. Five lit rooms cost no lights at all.
 */
export class Paint extends MeshStandardMaterial {
  readonly glow = { value: 0 };

  constructor(options: MeshStandardMaterialParameters = {}) {
    super({ vertexColors: true, roughness: 0.86, ...options });
  }

  override onBeforeCompile(shader: WebGLProgramParametersWithUniforms): void {
    shader.uniforms.glow = this.glow;
    shader.uniforms.lamplight = { value: LAMPLIGHT };
    shader.vertexShader = `attribute float lamp;\nvarying float vLamp;\n${shader.vertexShader.replace(
      '#include <begin_vertex>',
      '#include <begin_vertex>\nvLamp = lamp;',
    )}`;
    shader.fragmentShader = `uniform float glow;\nuniform vec3 lamplight;\nvarying float vLamp;\n${shader.fragmentShader.replace(
      '#include <emissivemap_fragment>',
      '#include <emissivemap_fragment>\ntotalEmissiveRadiance += vColor.rgb * lamplight * vLamp * glow;',
    )}`;
  }
}

/** A drawn face. It gives off a little light of its own, so it can be read in the evening. */
export const facePaint = (picture: CanvasTexture) =>
  new MeshStandardMaterial({
    map: picture,
    emissiveMap: picture,
    emissive: '#ffffff',
    emissiveIntensity: 0.5,
    roughness: 0.7,
  });

export function showPicture(face: MeshStandardMaterial, picture: CanvasTexture) {
  if (face.map === picture) return;
  face.map = picture;
  face.emissiveMap = picture;
}
