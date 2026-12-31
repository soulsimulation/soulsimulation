/** What reads a model file, with its two decoders: a file of its own, so that the page's first part does not carry it. gltf-assets.ts asks for
 *  it together with the first model a world has, so it comes beside that model; a world without models never asks. */
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { DRACOLoader } from 'three/addons/loaders/DRACOLoader.js';
import { MeshoptDecoder } from 'three/addons/libs/meshopt_decoder.module.js';
import { BASE } from '../start/base-path.ts';

export const makeLoader = () => new GLTFLoader().setDRACOLoader(new DRACOLoader().setDecoderPath(BASE + '/mars-assets/draco/')).setMeshoptDecoder(MeshoptDecoder);
/** The decoder that all loaders of the page share works beside the page's thread from now on. */
export const decodeBeside = () => MeshoptDecoder.useWorkers(1);
