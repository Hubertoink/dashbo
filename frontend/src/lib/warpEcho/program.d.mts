import type { loginEcho } from './preset';

export class EchoProgram {
  constructor(canvas: HTMLCanvasElement, fragment: string);
  draw(settings: typeof loginEcho, aspect: number, phase: number): void;
  dispose(): void;
}
