/* ==========================================================================
   CURFEW // MODEL S-01 — Web Animations API Split-Flap Physics & Drum Roll
   ========================================================================== */

(() => {
  'use strict';

  const Curfew = (window.Curfew = window.Curfew || {});

  class FlipDigit {
    /**
     * @param {HTMLElement} el
     * @param {number} drumIndex 0..5
     * @param {SoundEngine} sound
     */
    constructor(el, drumIndex, sound) {
      this.el = el;
      this.drumIndex = drumIndex;
      this.sound = sound;
      this.current = el.dataset.digit || '0';
      this.activeAnims = [];
      this.rollTimers = [];
      this.flipToken = 0;

      el.innerHTML = `
        <div class="flap-half card-top">
          <span class="flap-glyph">${this.current}</span>
          <span class="flap-shade"></span>
        </div>
        <div class="flap-half card-bottom">
          <span class="flap-glyph">${this.current}</span>
          <span class="flap-shade"></span>
        </div>
        <div class="flap-half flap-top">
          <span class="flap-glyph">${this.current}</span>
          <span class="flap-shade"></span>
        </div>
        <div class="flap-half flap-bottom">
          <span class="flap-glyph">${this.current}</span>
          <span class="flap-shade"></span>
        </div>
        <div class="flip-split-line"></div>
      `;

      this.cardTopGlyph = el.querySelector('.card-top .flap-glyph');
      this.cardBottomGlyph = el.querySelector('.card-bottom .flap-glyph');
      this.flapTopGlyph = el.querySelector('.flap-top .flap-glyph');
      this.flapBottomGlyph = el.querySelector('.flap-bottom .flap-glyph');

      this.cardTopShade = el.querySelector('.card-top .flap-shade');
      this.cardBottomShade = el.querySelector('.card-bottom .flap-shade');
      this.flapTop = el.querySelector('.flap-top');
      this.flapTopShade = el.querySelector('.flap-top .flap-shade');
      this.flapBottom = el.querySelector('.flap-bottom');
      this.flapBottomShade = el.querySelector('.flap-bottom .flap-shade');
    }

    cancelRoll() {
      this.rollTimers.forEach((id) => clearTimeout(id));
      this.rollTimers = [];
    }

    cancelAnims() {
      this.activeAnims.forEach((a) => {
        try { a.cancel(); } catch (_) {}
      });
      this.activeAnims = [];
    }

    /**
     * Set digit with optional stagger & multi-step Solari mechanical drum roll.
     * @param {string} targetChar '0'..'9'
     * @param {{ staggerMs?: number, roll?: boolean, silent?: boolean }} opts
     */
    set(targetChar, opts = {}) {
      const { staggerMs = 0, roll = false, silent = false } = opts;
      this.cancelRoll();

      if (targetChar === this.current && this.activeAnims.length === 0) {
        return;
      }

      if (!roll) {
        if (staggerMs > 0) {
          this.rollTimers.push(setTimeout(() => this.flipSingle(targetChar, 1.0, false, silent), staggerMs));
        } else {
          this.flipSingle(targetChar, 1.0, false, silent);
        }
        return;
      }

      const fromNum = Number(this.current) || 0;
      const toNum = Number(targetChar) || 0;
      const rawSteps = (fromNum - toNum + 10) % 10;
      const stepCount = Math.min(3, Math.max(1, rawSteps));

      const sequence = [];
      for (let i = 1; i < stepCount; i++) {
        sequence.push(String((fromNum - i + 10) % 10));
      }
      sequence.push(targetChar);

      sequence.forEach((ch, idx) => {
        const isLast = idx === sequence.length - 1;
        const delay = staggerMs + idx * 70;
        this.rollTimers.push(setTimeout(() => {
          this.flipSingle(ch, isLast ? 0.94 : 0.46, !isLast, silent);
        }, delay));
      });
    }

    flipSingle(nextChar, speedScale = 1.0, skipRecoil = false, silent = false) {
      if (nextChar === this.current && this.activeAnims.length === 0) {
        return;
      }

      this.flipToken += 1;
      const myToken = this.flipToken;

      this.cancelAnims();
      this.cardBottomGlyph.textContent = this.current;
      this.flapTopGlyph.textContent = this.current;

      if (nextChar === this.current) return;

      const prevChar = this.current;
      this.current = nextChar;

      this.cardTopGlyph.textContent = nextChar;
      this.cardBottomGlyph.textContent = prevChar;
      this.flapTopGlyph.textContent = prevChar;
      this.flapBottomGlyph.textContent = nextChar;

      const topMs = Math.max(48, Math.round(120 * speedScale));
      const botMs = Math.max(80, Math.round(215 * speedScale));

      if (typeof this.flapTop.animate !== 'function') {
        this.cardBottomGlyph.textContent = nextChar;
        this.flapTopGlyph.textContent = nextChar;
        if (!silent) this.sound.playFlap(this.drumIndex);
        return;
      }

      const animTop = this.flapTop.animate(
        [{ transform: 'rotateX(0deg)' }, { transform: 'rotateX(-90deg)' }],
        { duration: topMs, easing: 'cubic-bezier(0.55, 0.04, 0.8, 0.28)', fill: 'forwards' }
      );

      const animTopShade = this.flapTopShade.animate(
        [{ opacity: 0 }, { opacity: 1 }],
        { duration: topMs, easing: 'linear', fill: 'forwards' }
      );

      const animCardTopShade = this.cardTopShade.animate(
        [{ opacity: 0.9 }, { opacity: 0 }],
        { duration: topMs + 50, easing: 'ease-out', fill: 'forwards' }
      );

      const animBot = this.flapBottom.animate(
        [
          { transform: 'rotateX(90deg)' },
          { transform: 'rotateX(-6.5deg)', offset: 0.63 },
          { transform: 'rotateX(2.8deg)', offset: 0.84 },
          { transform: 'rotateX(0deg)' }
        ],
        { delay: topMs, duration: botMs, easing: 'cubic-bezier(0.22, 0.78, 0.32, 1)', fill: 'both' }
      );

      const animBotShade = this.flapBottomShade.animate(
        [{ opacity: 0.95 }, { opacity: 0 }],
        { delay: topMs, duration: botMs, easing: 'ease-out', fill: 'both' }
      );

      const animCardBotShade = this.cardBottomShade.animate(
        [{ opacity: 0 }, { opacity: 0.8, offset: 0.45 }, { opacity: 0 }],
        { delay: topMs, duration: botMs, easing: 'ease-out', fill: 'both' }
      );

      this.activeAnims = [animTop, animTopShade, animCardTopShade, animBot, animBotShade, animCardBotShade];
      if (!silent) this.sound.playFlap(this.drumIndex);

      animBot.finished.then(() => {
        if (this.flipToken !== myToken) return;
        this.cardBottomGlyph.textContent = nextChar;
        this.flapTopGlyph.textContent = nextChar;
        this.cancelAnims();
      }).catch(() => {});
    }
  }

  Curfew.FlipDigit = FlipDigit;
})();
