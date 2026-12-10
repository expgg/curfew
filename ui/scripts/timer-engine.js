/* ==========================================================================
   CURFEW // MODEL S-01 — Drift-Free Countdown State Machine
   ========================================================================== */

(() => {
  'use strict';

  const Curfew = (window.Curfew = window.Curfew || {});
  const MAX_SECONDS = 99 * 3600 + 59 * 60 + 59;

  class TimerEngine {
    constructor({ bridge, sound, onChange, onSubSecond }) {
      this.bridge = bridge;
      this.sound = sound;
      this.onChange = onChange;
      this.onSubSecond = onSubSecond;

      this.mode = 'standby'; // 'standby' | 'armed' | 'paused' | 'critical' | 'triggered'
      this.configuredSeconds = 1800;
      this.remainingSeconds = 1800;
      this.targetTimestampMs = null;
      this.tickHandle = null;
    }

    static splitHMS(totalSeconds) {
      const clamped = Math.max(0, Math.min(MAX_SECONDS, Math.floor(totalSeconds)));
      const h = Math.floor(clamped / 3600);
      const m = Math.floor((clamped % 3600) / 60);
      const s = clamped % 60;
      return {
        h,
        m,
        s,
        hStr: String(h).padStart(2, '0'),
        mStr: String(m).padStart(2, '0'),
        sStr: String(s).padStart(2, '0')
      };
    }

    isEditable() {
      return this.mode === 'standby' || this.mode === 'paused';
    }

    getSliderMaxSeconds() {
      return Math.max(7200, this.configuredSeconds);
    }

    getTargetTimestampMs() {
      if (this.mode === 'armed' || this.mode === 'critical') {
        return this.targetTimestampMs;
      }
      return Date.now() + this.remainingSeconds * 1000;
    }

    clearTicker() {
      if (this.tickHandle) {
        clearInterval(this.tickHandle);
        this.tickHandle = null;
      }
    }

    startTicker() {
      this.clearTicker();
      this.targetTimestampMs = Date.now() + this.remainingSeconds * 1000;

      this.tickHandle = setInterval(() => {
        const diffMs = this.targetTimestampMs - Date.now();
        const nextRemaining = Math.max(0, Math.ceil(diffMs / 1000));
        const subSecond = Math.floor((diffMs % 1000) / 500);

        if (typeof this.onSubSecond === 'function') {
          this.onSubSecond(subSecond === 0);
        }

        if (nextRemaining !== this.remainingSeconds) {
          this.remainingSeconds = nextRemaining;

          if (this.remainingSeconds <= 10 && this.remainingSeconds > 0) {
            this.mode = 'critical';
            this.sound.playWarningPulse(this.remainingSeconds);
          } else if (this.remainingSeconds === 0) {
            this.triggerShutdown();
            return;
          }

          this.emit(false);
        }
      }, 120);
    }

    arm() {
      if (this.remainingSeconds <= 0) return;
      this.sound.playRelay(true);
      this.mode = this.remainingSeconds <= 10 ? 'critical' : 'armed';
      this.startTicker();
      this.bridge.send('arm', { seconds: this.remainingSeconds });
      this.emit(false, 'arm');
    }

    pause() {
      this.sound.playKey(520);
      this.clearTicker();
      this.mode = 'paused';
      this.bridge.send('pause', { remaining: this.remainingSeconds });
      this.emit(false, 'pause');
    }

    abort() {
      this.sound.playRelay(false);
      this.clearTicker();
      this.mode = 'standby';
      this.remainingSeconds = this.configuredSeconds;
      this.bridge.send('abort');
      this.emit(true, 'abort');
    }

    setPreset(seconds, cascade = true) {
      this.sound.playKey(660);
      this.clearTicker();
      const clamped = Math.max(1, Math.min(MAX_SECONDS, seconds));
      this.mode = 'standby';
      this.configuredSeconds = clamped;
      this.remainingSeconds = clamped;
      this.bridge.send('abort');
      this.emit(cascade, 'preset');
    }

    setFromSlider(seconds) {
      if (this.mode === 'triggered') return;
      const clamped = Math.max(60, Math.min(MAX_SECONDS, seconds));
      if (clamped === this.remainingSeconds) return;

      this.remainingSeconds = clamped;
      if (this.mode === 'standby') {
        this.configuredSeconds = clamped;
      } else {
        this.configuredSeconds = Math.max(this.configuredSeconds, clamped);
        if (this.mode === 'armed' || this.mode === 'critical') {
          this.targetTimestampMs = Date.now() + clamped * 1000;
          this.mode = clamped > 10 ? 'armed' : 'critical';
          this.bridge.send('arm', { seconds: clamped });
        }
      }
      this.emit(false, 'slider');
    }

    addSeconds(delta) {
      if (this.mode === 'triggered') return;
      this.sound.playKey(delta > 0 ? 740 : 540);

      const minFloor = delta < 0 && this.remainingSeconds > 60 ? 60 : 1;
      const next = Math.max(minFloor, Math.min(MAX_SECONDS, this.remainingSeconds + delta));
      if (next === this.remainingSeconds) return;

      this.remainingSeconds = next;

      if (this.mode === 'standby') {
        this.configuredSeconds = next;
      } else {
        this.configuredSeconds = Math.max(this.configuredSeconds, next);
        if (this.mode === 'armed' || this.mode === 'critical') {
          this.targetTimestampMs = Date.now() + next * 1000;
          this.mode = next > 10 ? 'armed' : 'critical';
          this.bridge.send('arm', { seconds: next });
        }
      }

      this.emit(false, 'nudge');
    }

    adjustUnit(unit, delta) {
      if (!this.isEditable()) return;
      const stepMap = { hours: 3600, minutes: 60, seconds: 1 };
      const step = stepMap[unit] || 60;
      const next = Math.max(0, Math.min(MAX_SECONDS, this.remainingSeconds + delta * step));
      if (next === this.remainingSeconds) return;

      this.remainingSeconds = next;
      this.configuredSeconds = next;
      this.emit(false, 'edit');
    }

    setUnitDirect(unit, value) {
      if (!this.isEditable()) return;
      const { h, m, s } = TimerEngine.splitHMS(this.remainingSeconds);

      const nh = unit === 'hours' ? Math.max(0, Math.min(99, value)) : h;
      const nm = unit === 'minutes' ? Math.max(0, Math.min(59, value)) : m;
      const ns = unit === 'seconds' ? Math.max(0, Math.min(59, value)) : s;

      const total = nh * 3600 + nm * 60 + ns;
      this.remainingSeconds = total;
      this.configuredSeconds = total;
      this.emit(false, 'edit');
    }

    triggerShutdown(sendIpc = true) {
      this.clearTicker();
      this.remainingSeconds = 0;
      this.mode = 'triggered';
      if (sendIpc) this.bridge.send('execute_shutdown');
      this.emit(false, 'triggered');
    }

    syncFromNative(payload) {
      if (!payload) return;
      if (payload.type === 'abort') {
        this.sound.playRelay(false);
        this.clearTicker();
        this.mode = 'standby';
        this.remainingSeconds = this.configuredSeconds;
        this.emit(true, 'native_abort');
      } else if (payload.type === 'sync' && typeof payload.remaining === 'number') {
        const next = Math.max(1, Math.min(MAX_SECONDS, payload.remaining));
        this.remainingSeconds = next;
        this.configuredSeconds = Math.max(this.configuredSeconds, next);
        if (this.mode === 'armed' || this.mode === 'critical') {
          this.targetTimestampMs = Date.now() + next * 1000;
          this.mode = next <= 10 ? 'critical' : 'armed';
        }
        this.emit(false, 'native_sync');
      } else if (payload.type === 'triggered') {
        this.triggerShutdown(false);
      }
    }

    emit(cascade = false, reason = 'tick') {
      if (typeof this.onChange === 'function') {
        this.onChange({
          mode: this.mode,
          configuredSeconds: this.configuredSeconds,
          remainingSeconds: this.remainingSeconds,
          sliderMaxSeconds: this.getSliderMaxSeconds(),
          targetTimestampMs: this.getTargetTimestampMs(),
          cascade,
          reason
        });
      }
    }
  }

  Curfew.TimerEngine = TimerEngine;
})();
