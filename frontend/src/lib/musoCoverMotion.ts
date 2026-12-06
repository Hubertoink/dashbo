// Positions and velocities are measured in sleeves and sleeves per millisecond.
export class MusoCoverMotion {
  position = 0;
  target = 0;
  private frame = 0;
  private wheelPosition: number | undefined;
  private snapTimer: ReturnType<typeof setTimeout> | undefined;
  private previousFrame = 0;
  private decay = 95;

  constructor(private paint: (position: number) => void, private reduced: () => boolean) {}

  stop() {
    cancelAnimationFrame(this.frame);
    clearTimeout(this.snapTimer);
    this.frame = 0;
    this.wheelPosition = undefined;
    this.target = this.position;
  }

  place(position: number) {
    this.position = position;
    this.paint(position);
  }

  glide(target: number, decay = 95) {
    this.target = target;
    this.decay = decay;
    if (this.reduced()) {
      this.place(target);
    } else if (!this.frame && this.position !== target) {
      this.previousFrame = performance.now();
      this.frame = requestAnimationFrame(this.animate);
    }
  }

  private animate = (now: number) => {
    const remaining = this.target - this.position;
    const fraction = -Math.expm1(-Math.max(0, now - this.previousFrame) / this.decay);
    this.place(Math.abs(remaining) < .001 || this.reduced() ? this.target : this.position + remaining * fraction);
    this.previousFrame = now;
    this.frame = this.position === this.target ? 0 : requestAnimationFrame(this.animate);
  };

  wheel(delta: number) {
    clearTimeout(this.snapTimer);
    // Trackpads already supply a momentum tail. Follow every delta, then centre once.
    // Keep the fractional remainder between slow notches as well.
    this.wheelPosition = (this.wheelPosition ?? this.target) + delta / 70;
    // Give the first input an immediate response, even if the next frame is late.
    if (!this.frame) this.place(this.position + (this.wheelPosition - this.position) * .25);
    this.glide(this.wheelPosition, 48);
    this.snapTimer = setTimeout(() => this.glide(Math.round(this.target)), 145);
  }

  settle(velocity: number, touch: boolean, direction: number, spacing: number) {
    const glideTime = touch ? 225 : 170;
    const limit = touch ? 5 : 4;
    const travel = this.reduced() ? 0 : Math.max(-limit, Math.min(limit, velocity * glideTime));
    const margin = Math.min(.18, 30 / spacing);
    let end = Math.round(this.position + travel);
    if (direction > 0) end = Math.max(end, Math.ceil(this.position - margin));
    if (direction < 0) end = Math.min(end, Math.floor(this.position + margin));
    const decay = velocity ? Math.max(65, Math.min(glideTime, Math.abs((end - this.position) / velocity))) : 95;
    this.glide(end, decay);
  }
}
