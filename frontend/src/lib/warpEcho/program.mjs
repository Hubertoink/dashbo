const vertex = "attribute vec2 point; void main(){ gl_Position = vec4(point, 0.0, 1.0); }";

export class EchoProgram {

  constructor(canvas, fragment) {
    this.canvas = canvas;
    this.uniforms = new Map();
    const gl = canvas.getContext("webgl", {
      alpha: true, antialias: false, depth: false, premultipliedAlpha: true,
    });
    if (!gl) throw new Error("Warp Echo benötigt WebGL. Bitte die Grafikbeschleunigung aktivieren.");
    this.gl = gl;
    const program = gl.createProgram();
    for (const [type, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]]) {
      const shader = gl.createShader(type);
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader) ?? "Shader compilation failed");
      gl.attachShader(program, shader);
      gl.deleteShader(shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program) ?? "Shader linking failed");
    this.program = program;
    this.buffer = gl.createBuffer();
    gl.useProgram(program);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const point = gl.getAttribLocation(program, "point");
    gl.enableVertexAttribArray(point);
    gl.vertexAttribPointer(point, 2, gl.FLOAT, false, 0, 0);
    for (let i = 0; i < gl.getProgramParameter(program, gl.ACTIVE_UNIFORMS); i++) {
      const { name } = gl.getActiveUniform(program, i);
      this.uniforms.set(name, gl.getUniformLocation(program, name));
    }
  }
  draw(settings, aspect, phase, tile = [0, 0, 1, 1]) {
    const gl = this.gl;
    const uniform = (name) => this.uniforms.get(name) ?? null;
    gl.viewport(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight);
    gl.uniform2f(uniform("size"), gl.drawingBufferWidth, gl.drawingBufferHeight);
    gl.uniform4fv(uniform("windowUV"), tile);
    gl.uniform1f(uniform("aspect"), aspect);
    gl.uniform1f(uniform("phase"), phase % 1);
    for (const key of ["density", "bend", "opening", "glow", "grain", "warp", "shift", "paperGrain"]) gl.uniform1f(uniform(key), settings[key]);
    for (const key of ["halo", "rim", "core"]) gl.uniform3fv(uniform(key), settings[key]);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
  dispose() {
    this.gl.deleteBuffer(this.buffer);
    this.gl.deleteProgram(this.program);
  }
}
