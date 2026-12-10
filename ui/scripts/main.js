/* ==========================================================================
   CURFEW // MODEL S-01 — Application Bootstrap, 60fps Vernier Fader & Sync
   ========================================================================== */

(() => {
  'use strict';

  const { bridge, SoundEngine, FlipDigit, TimerEngine, attachInputHandlers } = window.Curfew;

  // DOM References
  const chassis = document.getElementById('chassis');
  const statusWord = document.getElementById('statusWord');
  const subsecPulse = document.getElementById('subsecPulse');
  const etaValue = document.getElementById('etaValue');
  const masterLabel = document.getElementById('masterLabel');
  const btnMaster = document.getElementById('btnMaster');
  const btnReset = document.getElementById('btnReset');
  const btnAbort = document.getElementById('btnAbort');
  const btnMinusTen = document.getElementById('btnMinusTen');
  const btnPlusTen = document.getElementById('btnPlusTen');
  const finishButtons = Array.from(document.querySelectorAll('.finish-btn'));
  const soundToggle = document.getElementById('soundToggle');
  const soundLed = soundToggle.querySelector('.hw-switch-led');
  const vernierSlider = document.getElementById('vernierSlider');
  const vernierFill = document.getElementById('vernierFill');
  const vernierThumb = document.getElementById('vernierThumb');
  const vernierScaleMax = document.getElementById('vernierScaleMax');
  const warningOverlay = document.getElementById('warningOverlay');
  const warningCountdown = document.getElementById('warningCountdown');
  const warningCopy = document.getElementById('warningCopy');
  const btnSnooze = document.getElementById('btnSnooze');
  const btnOverlayAbort = document.getElementById('btnOverlayAbort');
  const colonPips = Array.from(document.querySelectorAll('.colon-pip'));
  const presetKeys = Array.from(document.querySelectorAll('.keycap[data-seconds]'));

  // Sound Engine with subtle LED flicker on acoustic events
  let ledPingTimeout = null;
  const sound = new SoundEngine(() => {
    soundLed.classList.add('is-ping');
    clearTimeout(ledPingTimeout);
    ledPingTimeout = setTimeout(() => soundLed.classList.remove('is-ping'), 90);
  });

  // 6 Physical Split-Flap Drums
  const digits = {
    h1: new FlipDigit(document.getElementById('d-h1'), 0, sound),
    h2: new FlipDigit(document.getElementById('d-h2'), 1, sound),
    m1: new FlipDigit(document.getElementById('d-m1'), 2, sound),
    m2: new FlipDigit(document.getElementById('d-m2'), 3, sound),
    s1: new FlipDigit(document.getElementById('d-s1'), 4, sound),
    s2: new FlipDigit(document.getElementById('d-s2'), 5, sound)
  };

  function formatClockTime(tsMs) {
    return new Date(tsMs).toLocaleTimeString([], {
      hour: '2-digit',
      minute: '2-digit',
      second: '2-digit',
      hour12: false
    });
  }

  function formatScaleMax(seconds) {
    const hrs = seconds / 3600;
    return Number.isInteger(hrs) ? `${hrs}H` : `${Math.round(seconds / 60)}M`;
  }

  function renderDigits(totalSeconds, cascade, silent = false) {
    const { hStr, mStr, sStr } = TimerEngine.splitHMS(totalSeconds);
    const step = cascade ? 52 : 0;
    digits.h1.set(hStr[0], { staggerMs: step * 0, roll: cascade, silent });
    digits.h2.set(hStr[1], { staggerMs: step * 1, roll: cascade, silent });
    digits.m1.set(mStr[0], { staggerMs: step * 2, roll: cascade, silent });
    digits.m2.set(mStr[1], { staggerMs: step * 3, roll: cascade, silent });
    digits.s1.set(sStr[0], { staggerMs: step * 4, roll: cascade, silent });
    digits.s2.set(sStr[1], { staggerMs: step * 5, roll: cascade, silent });
  }

  function setVernierRatio(ratio, currentSec, maxSec) {
    const clamped = Math.max(0, Math.min(1, ratio));
    vernierFill.style.transform = `scaleX(${clamped.toFixed(4)})`;
    vernierThumb.style.left = `${(clamped * 100).toFixed(2)}%`;
    vernierSlider.setAttribute('aria-valuemax', String(maxSec));
    vernierSlider.setAttribute('aria-valuenow', String(Math.round(currentSec)));
    vernierScaleMax.textContent = formatScaleMax(maxSec);
  }

  // Smooth 60fps vernier fader & centisecond counter while armed
  let rafId = null;
  function updateVernierLoop() {
    if (timer.mode === 'armed' || timer.mode === 'critical') {
      const maxMs = timer.getSliderMaxSeconds() * 1000;
      const remMs = Math.max(0, timer.targetTimestampMs - Date.now());
      setVernierRatio(remMs / maxMs, remMs / 1000, maxMs / 1000);
      const cs = Math.floor((remMs % 1000) / 10);
      subsecPulse.textContent = `.${String(cs).padStart(2, '0')}`;
      rafId = requestAnimationFrame(updateVernierLoop);
    } else {
      rafId = null;
    }
  }

  function ensureVernierLoop(active) {
    if (active && !rafId) {
      rafId = requestAnimationFrame(updateVernierLoop);
    } else if (!active && rafId) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
  }

  function syncUI(snapshot) {
    const { mode, configuredSeconds, remainingSeconds, sliderMaxSeconds, targetTimestampMs, cascade, reason } = snapshot;

    chassis.dataset.state = mode === 'triggered' ? 'critical' : mode;

    switch (mode) {
      case 'standby':
        statusWord.textContent = 'STANDBY';
        masterLabel.textContent = 'ARM SHUTDOWN';
        btnAbort.disabled = true;
        warningOverlay.hidden = true;
        btnSnooze.hidden = false;
        btnOverlayAbort.textContent = 'ABORT NOW';
        warningCopy.textContent = 'Windows shutdown sequence queued. Unsaved work will be closed.';
        subsecPulse.textContent = '.00';
        colonPips.forEach((p) => p.classList.remove('is-dim'));
        ensureVernierLoop(false);
        break;
      case 'armed':
        statusWord.textContent = 'ARMED // ACTIVE';
        masterLabel.textContent = 'PAUSE TIMER';
        btnAbort.disabled = false;
        warningOverlay.hidden = true;
        ensureVernierLoop(true);
        break;
      case 'paused':
        statusWord.textContent = 'HOLD // PAUSED';
        masterLabel.textContent = 'RESUME TIMER';
        btnAbort.disabled = false;
        warningOverlay.hidden = true;
        subsecPulse.textContent = 'HOLD';
        colonPips.forEach((p) => p.classList.remove('is-dim'));
        ensureVernierLoop(false);
        break;
      case 'critical':
        statusWord.textContent = 'FINAL COUNTDOWN';
        masterLabel.textContent = 'PAUSE TIMER';
        btnAbort.disabled = false;
        btnSnooze.hidden = false;
        btnOverlayAbort.textContent = 'ABORT NOW';
        warningCountdown.textContent = String(remainingSeconds);
        warningOverlay.hidden = false;
        ensureVernierLoop(true);
        break;
      case 'triggered':
        statusWord.textContent = 'DISPATCHED';
        warningCountdown.textContent = '0';
        subsecPulse.textContent = '.00';
        btnSnooze.hidden = true;
        btnOverlayAbort.textContent = 'RESET UNIT';
        warningCopy.textContent = bridge.isNative
          ? 'Executing native Windows InitiateShutdownW sequence...'
          : 'Preview complete — Windows power-off signal fires here once wired to Rust.';
        warningOverlay.hidden = false;
        ensureVernierLoop(false);
        break;
    }

    btnMaster.disabled = remainingSeconds <= 0 && mode === 'standby';
    renderDigits(remainingSeconds, cascade, reason === 'boot');

    if (mode !== 'armed' && mode !== 'critical') {
      setVernierRatio(remainingSeconds / sliderMaxSeconds, remainingSeconds, sliderMaxSeconds);
    }

    etaValue.textContent = remainingSeconds > 0 ? formatClockTime(targetTimestampMs) : '00:00:00';

    presetKeys.forEach((key) => {
      key.classList.toggle('is-selected', configuredSeconds === Number(key.dataset.seconds));
    });
  }

  const timer = new TimerEngine({
    bridge,
    sound,
    onChange: syncUI,
    onSubSecond: (isDim) => {
      colonPips.forEach((p) => p.classList.toggle('is-dim', isDim));
    }
  });

  attachInputHandlers({
    timer,
    sound,
    controls: {
      btnMaster,
      btnReset,
      btnAbort,
      btnMinusTen,
      btnPlusTen,
      btnSnooze,
      btnOverlayAbort,
      presetKeys,
      vernierSlider
    }
  });

  // 3-Position Segmented Finish Selector (Obsidian / Putty / Olive)
  function applyTheme(themeId) {
    document.documentElement.dataset.theme = themeId;
    finishButtons.forEach((btn) => {
      btn.classList.toggle('is-active', btn.dataset.theme === themeId);
    });
    try {
      localStorage.setItem('curfew_theme', themeId);
    } catch (_) {}
  }

  finishButtons.forEach((btn) => {
    btn.addEventListener('click', () => {
      sound.playKey(640);
      applyTheme(btn.dataset.theme);
    });
  });

  soundToggle.addEventListener('click', () => {
    sound.enabled = !sound.enabled;
    soundToggle.classList.toggle('is-active', sound.enabled);
    soundToggle.setAttribute('aria-pressed', String(sound.enabled));
    if (sound.enabled) sound.playKey(820);
  });

  const btnPin = document.getElementById('btnPin');
  let isPinned = false;

  function applyPin(pinned, notifyNative = true) {
    isPinned = Boolean(pinned);
    btnPin.classList.toggle('is-pinned', isPinned);
    btnPin.setAttribute('aria-pressed', String(isPinned));
    btnPin.title = isPinned ? 'Pinned on Top (Click to Unpin)' : 'Always on Top (Pin)';
    if (notifyNative) {
      bridge.send('set_always_on_top', { pinned: isPinned });
    }
    try {
      localStorage.setItem('curfew_pinned', isPinned ? '1' : '0');
    } catch (_) {}
  }

  btnPin.addEventListener('click', () => {
    sound.playKey(isPinned ? 560 : 780);
    applyPin(!isPinned, true);
  });

  document.getElementById('btnMinimize').addEventListener('click', () => {
    sound.playKey(500);
    bridge.send('minimize');
  });

  document.getElementById('btnClose').addEventListener('click', () => {
    sound.playKey(460);
    bridge.send('close');
  });

  // Native WebView2 window integration (transparent shell + frameless titlebar drag + tray sync)
  if (bridge.isNative) {
    document.documentElement.classList.add('is-native');
  }

  const bezelTop = document.querySelector('.bezel-top');
  if (bezelTop) {
    bezelTop.addEventListener('mousedown', (e) => {
      if (e.button !== 0) return;
      if (e.target.closest('button, .finish-selector, .win-buttons')) return;
      bridge.send('drag_window');
    });
  }

  window.Curfew.syncFromNative = (payload) => timer.syncFromNative(payload);

  // Restore saved finish & pin state, then trigger mechanical wake-up roll (00:00:00 -> 00:30:00)
  try {
    const saved = localStorage.getItem('curfew_theme');
    if (saved === 'obsidian' || saved === 'putty' || saved === 'olive') {
      applyTheme(saved);
    }
    if (localStorage.getItem('curfew_pinned') === '1') {
      applyPin(true, true);
    }
  } catch (_) {}

  setTimeout(() => timer.emit(true, 'boot'), 90);

  // Keep live ETA clock ticking in standby
  setInterval(() => {
    if (timer.remainingSeconds > 0 && (timer.mode === 'standby' || timer.mode === 'paused')) {
      etaValue.textContent = formatClockTime(timer.getTargetTimestampMs());
    }
  }, 1000);
})();
