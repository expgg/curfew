/* ==========================================================================
   CURFEW // MODEL S-01 — Multi-Layered Mechanical Acoustic Synthesizer
   Pure Web Audio API (zero external audio files).
   ========================================================================== */

(() => {
  'use strict';

  const Curfew = (window.Curfew = window.Curfew || {});

  class SoundEngine {
    constructor(onPing = null) {
      this.enabled = true;
      this.ctx = null;
      this.masterBus = null;
      this.noiseBuffer = null;
      this.lastFlapAt = 0;
      this.onPing = onPing;
    }

    ensureReady() {
      if (!this.enabled) return null;

      if (!this.ctx) {
        const AudioCtx = window.AudioContext || window.webkitAudioContext;
        if (!AudioCtx) return null;

        this.ctx = new AudioCtx();

        // Master compressor keeps rapid 6-drum cascades punchy without clipping
        const compressor = this.ctx.createDynamicsCompressor();
        compressor.threshold.value = -16;
        compressor.knee.value = 12;
        compressor.ratio.value = 4;
        compressor.attack.value = 0.002;
        compressor.release.value = 0.08;

        const masterGain = this.ctx.createGain();
        masterGain.gain.value = 0.85;

        compressor.connect(masterGain);
        masterGain.connect(this.ctx.destination);
        this.masterBus = compressor;

        // Pre-compute shaped noise buffer once (60ms)
        const len = Math.floor(this.ctx.sampleRate * 0.06);
        this.noiseBuffer = this.ctx.createBuffer(1, len, this.ctx.sampleRate);
        const data = this.noiseBuffer.getChannelData(0);
        let b0 = 0;
        for (let i = 0; i < len; i++) {
          const white = Math.random() * 2 - 1;
          b0 = 0.65 * b0 + 0.35 * white; // slightly warm pink-ish tilt
          data[i] = b0;
        }
      }

      if (this.ctx.state === 'suspended') {
        this.ctx.resume().catch(() => {});
      }

      return this.ctx;
    }

    pingLed() {
      if (typeof this.onPing === 'function') this.onPing();
    }

    /**
     * 3-layer split-flap mechanical clack:
     * 1) Retaining pawl release tick
     * 2) Acetate flap slap against lower stop
     * 3) Bakelite/aluminum chassis low-end resonance
     * @param {number} drumIndex 0..5 (H1..S2) for subtle physical pitch offset
     */
    playFlap(drumIndex = 4) {
      const ctx = this.ensureReady();
      if (!ctx || !this.masterBus) return;

      const now = ctx.currentTime;
      if (now - this.lastFlapAt < 0.018) return;
      this.lastFlapAt = now;
      this.pingLed();

      // Slight organic variation + drum size pitch slope (hours slightly deeper)
      const jitter = 0.94 + Math.random() * 0.12;
      const drumScale = (0.9 + drumIndex * 0.03) * jitter;

      // Layer 1: Pawl release click (tiny 6ms transient)
      const pawl = ctx.createBufferSource();
      pawl.buffer = this.noiseBuffer;
      const pawlFilter = ctx.createBiquadFilter();
      pawlFilter.type = 'bandpass';
      pawlFilter.frequency.setValueAtTime(3200 * drumScale, now);
      pawlFilter.Q.setValueAtTime(2.6, now);
      const pawlGain = ctx.createGain();
      pawlGain.gain.setValueAtTime(0.11, now);
      pawlGain.gain.exponentialRampToValueAtTime(0.001, now + 0.008);
      pawl.connect(pawlFilter);
      pawlFilter.connect(pawlGain);
      pawlGain.connect(this.masterBus);
      pawl.start(now, 0, 0.01);

      // Layer 2: Acetate flap slap (delayed ~22ms to align with bottom settle)
      const slapTime = now + 0.018;
      const slap = ctx.createBufferSource();
      slap.buffer = this.noiseBuffer;
      const slapFilter = ctx.createBiquadFilter();
      slapFilter.type = 'bandpass';
      slapFilter.frequency.setValueAtTime(1380 * drumScale, slapTime);
      slapFilter.Q.setValueAtTime(1.2, slapTime);
      const slapGain = ctx.createGain();
      slapGain.gain.setValueAtTime(0.16, slapTime);
      slapGain.gain.exponentialRampToValueAtTime(0.001, slapTime + 0.028);
      slap.connect(slapFilter);
      slapFilter.connect(slapGain);
      slapGain.connect(this.masterBus);
      slap.start(slapTime, 0, 0.032);

      // Layer 3: Chassis thump resonance
      const body = ctx.createOscillator();
      const bodyGain = ctx.createGain();
      body.type = 'triangle';
      body.frequency.setValueAtTime(140 * drumScale, slapTime);
      body.frequency.exponentialRampToValueAtTime(48 * drumScale, slapTime + 0.034);
      bodyGain.gain.setValueAtTime(0.085, slapTime);
      bodyGain.gain.exponentialRampToValueAtTime(0.001, slapTime + 0.038);
      body.connect(bodyGain);
      bodyGain.connect(this.masterBus);
      body.start(slapTime);
      body.stop(slapTime + 0.04);
    }

    /** Tactile PBT keycap press thock */
    playKey(pitch = 640) {
      const ctx = this.ensureReady();
      if (!ctx || !this.masterBus) return;

      const now = ctx.currentTime;
      this.pingLed();

      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = 'triangle';
      osc.frequency.setValueAtTime(pitch * 0.34, now);
      osc.frequency.exponentialRampToValueAtTime(68, now + 0.026);
      gain.gain.setValueAtTime(0.09, now);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.028);
      osc.connect(gain);
      gain.connect(this.masterBus);
      osc.start(now);
      osc.stop(now + 0.03);

      const click = ctx.createBufferSource();
      click.buffer = this.noiseBuffer;
      const bp = ctx.createBiquadFilter();
      bp.type = 'bandpass';
      bp.frequency.setValueAtTime(2400, now);
      bp.Q.setValueAtTime(1.8, now);
      const cGain = ctx.createGain();
      cGain.gain.setValueAtTime(0.07, now);
      cGain.gain.exponentialRampToValueAtTime(0.001, now + 0.012);
      click.connect(bp);
      bp.connect(cGain);
      cGain.connect(this.masterBus);
      click.start(now, 0, 0.015);
    }

    /** Rotary encoder scroll detent */
    playDetent(direction = 1) {
      this.playKey(direction > 0 ? 780 : 560);
    }

    /** Heavy electromechanical relay latch for Arm / Abort */
    playRelay(engaged = true) {
      const ctx = this.ensureReady();
      if (!ctx || !this.masterBus) return;

      const now = ctx.currentTime;
      this.pingLed();

      const base = engaged ? 175 : 130;
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = 'sine';
      osc.frequency.setValueAtTime(base, now);
      osc.frequency.exponentialRampToValueAtTime(engaged ? 310 : 72, now + 0.055);
      gain.gain.setValueAtTime(0.11, now);
      gain.gain.exponentialRampToValueAtTime(0.001, now + 0.065);
      osc.connect(gain);
      gain.connect(this.masterBus);
      osc.start(now);
      osc.stop(now + 0.07);

      this.playKey(engaged ? 920 : 480);
    }

    /** Dual-harmonic Braun-style piezo pulse during final 10 seconds */
    playWarningPulse(secondsLeft) {
      const ctx = this.ensureReady();
      if (!ctx || !this.masterBus) return;

      const now = ctx.currentTime;
      this.pingLed();

      const urgent = secondsLeft <= 3;
      const freq = urgent ? 1046.5 : 880; // C6 vs A5

      [freq, freq * 1.5].forEach((f, idx) => {
        const osc = ctx.createOscillator();
        const gain = ctx.createGain();
        osc.type = 'sine';
        osc.frequency.setValueAtTime(f, now);

        const amp = idx === 0 ? 0.065 : 0.022;
        const dur = urgent ? 0.14 : 0.11;
        gain.gain.setValueAtTime(0.001, now);
        gain.gain.linearRampToValueAtTime(amp, now + 0.008);
        gain.gain.exponentialRampToValueAtTime(0.001, now + dur);

        osc.connect(gain);
        gain.connect(this.masterBus);
        osc.start(now);
        osc.stop(now + dur + 0.01);
      });
    }
  }

  Curfew.SoundEngine = SoundEngine;
})();
