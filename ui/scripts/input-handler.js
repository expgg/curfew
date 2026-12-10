/* ==========================================================================
   CURFEW // MODEL S-01 — Tactile Input Handler
   Hardware slider fader, wheel detents, vertical drum scrub, typing, hotkeys.
   ========================================================================== */

(() => {
  'use strict';

  const Curfew = (window.Curfew = window.Curfew || {});
  const WHEEL_STEP_THRESHOLD = 36;
  const DRAG_STEP_PX = 18;

  function attachInputHandlers({ timer, sound, controls }) {
    let typeBuffer = '';
    let typeTimeout = null;

    // 1. Drum Groups (Wheel, Vertical Scrub, Arrow Keys, Direct 2-Digit Typing)
    document.querySelectorAll('.drum-group').forEach((group) => {
      const unit = group.dataset.unit;
      let wheelAcc = 0;

      group.addEventListener('wheel', (e) => {
        e.preventDefault();
        if (!timer.isEditable()) return;

        wheelAcc += e.deltaY;
        if (Math.abs(wheelAcc) >= WHEEL_STEP_THRESHOLD) {
          const steps = Math.trunc(wheelAcc / WHEEL_STEP_THRESHOLD);
          wheelAcc -= steps * WHEEL_STEP_THRESHOLD;
          const dir = steps < 0 ? 1 : -1;
          sound.playDetent(dir);
          timer.adjustUnit(unit, dir);
        }
      }, { passive: false });

      let dragging = false;
      let lastY = 0;
      let dragAcc = 0;

      group.addEventListener('pointerdown', (e) => {
        if (e.button !== 0 || !timer.isEditable()) return;
        if (e.target.closest('.nudge-arrow')) return;
        dragging = true;
        lastY = e.clientY;
        dragAcc = 0;
        group.classList.add('is-scrubbing');
        group.setPointerCapture(e.pointerId);
      });

      group.addEventListener('pointermove', (e) => {
        if (!dragging) return;
        const dy = lastY - e.clientY;
        lastY = e.clientY;
        dragAcc += dy;
        while (Math.abs(dragAcc) >= DRAG_STEP_PX) {
          const dir = dragAcc > 0 ? 1 : -1;
          dragAcc -= dir * DRAG_STEP_PX;
          sound.playDetent(dir);
          timer.adjustUnit(unit, dir);
        }
      });

      const stopDrag = (e) => {
        if (!dragging) return;
        dragging = false;
        group.classList.remove('is-scrubbing');
        if (group.hasPointerCapture(e.pointerId)) {
          group.releasePointerCapture(e.pointerId);
        }
      };

      group.addEventListener('pointerup', stopDrag);
      group.addEventListener('pointercancel', stopDrag);

      group.addEventListener('keydown', (e) => {
        if (e.key === 'ArrowUp') {
          e.preventDefault();
          sound.playDetent(1);
          timer.adjustUnit(unit, 1);
        } else if (e.key === 'ArrowDown') {
          e.preventDefault();
          sound.playDetent(-1);
          timer.adjustUnit(unit, -1);
        } else if (/^\d$/.test(e.key)) {
          e.preventDefault();
          if (!timer.isEditable()) return;
          clearTimeout(typeTimeout);
          typeBuffer = (typeBuffer + e.key).slice(-2);
          group.classList.add('is-editing');
          sound.playKey(740);
          timer.setUnitDirect(unit, Number(typeBuffer));
          typeTimeout = setTimeout(() => {
            typeBuffer = '';
            group.classList.remove('is-editing');
          }, 950);
        }
      });

      group.addEventListener('blur', () => {
        typeBuffer = '';
        group.classList.remove('is-editing');
      });
    });

    // 2. Interactive Vernier Fader Slider (1-minute precision detents)
    const slider = controls.vernierSlider;
    let sliderDragging = false;
    let sliderMaxLocked = 7200;
    let lastMinuteStep = -1;

    function applySliderPointer(clientX) {
      const rect = slider.getBoundingClientRect();
      if (rect.width <= 0) return;
      const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
      const rawSec = ratio * sliderMaxLocked;
      const snappedMin = Math.max(1, Math.round(rawSec / 60));
      const snappedSec = Math.min(sliderMaxLocked, snappedMin * 60);

      if (snappedMin !== lastMinuteStep) {
        const dir = snappedMin > lastMinuteStep ? 1 : -1;
        if (lastMinuteStep !== -1) sound.playDetent(dir);
        lastMinuteStep = snappedMin;
      }
      timer.setFromSlider(snappedSec);
    }

    slider.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 || timer.mode === 'triggered') return;
      sliderDragging = true;
      sliderMaxLocked = timer.getSliderMaxSeconds();
      lastMinuteStep = Math.round(timer.remainingSeconds / 60);
      slider.classList.add('is-dragging');
      slider.setPointerCapture(e.pointerId);
      applySliderPointer(e.clientX);
    });

    slider.addEventListener('pointermove', (e) => {
      if (!sliderDragging) return;
      applySliderPointer(e.clientX);
    });

    const stopSliderDrag = (e) => {
      if (!sliderDragging) return;
      sliderDragging = false;
      slider.classList.remove('is-dragging');
      if (slider.hasPointerCapture(e.pointerId)) {
        slider.releasePointerCapture(e.pointerId);
      }
    };

    slider.addEventListener('pointerup', stopSliderDrag);
    slider.addEventListener('pointercancel', stopSliderDrag);

    slider.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowRight' || e.key === 'ArrowUp') {
        e.preventDefault();
        sound.playDetent(1);
        timer.addSeconds(60);
      } else if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') {
        e.preventDefault();
        sound.playDetent(-1);
        timer.addSeconds(-60);
      }
    });

    // 3. Micro-rocker +/- buttons below drums
    document.querySelectorAll('.nudge-arrow').forEach((btn) => {
      btn.addEventListener('click', () => {
        const delta = Number(btn.dataset.delta);
        sound.playDetent(delta);
        timer.adjustUnit(btn.dataset.unit, delta);
      });
    });

    // 4. Action Deck & Symmetrical -10M / +10M Trim Keys
    controls.btnMaster.addEventListener('click', () => {
      if (timer.mode === 'standby' || timer.mode === 'paused') {
        timer.arm();
      } else if (timer.mode === 'armed' || timer.mode === 'critical') {
        timer.pause();
      }
    });

    controls.btnAbort.addEventListener('click', () => timer.abort());
    controls.btnOverlayAbort.addEventListener('click', () => timer.abort());
    controls.btnReset.addEventListener('click', () => {
      timer.setPreset(timer.configuredSeconds || 1800, true);
    });
    controls.btnMinusTen.addEventListener('click', () => timer.addSeconds(-600));
    controls.btnPlusTen.addEventListener('click', () => timer.addSeconds(600));
    controls.btnSnooze.addEventListener('click', () => timer.addSeconds(300));

    controls.presetKeys.forEach((key) => {
      key.addEventListener('click', () => {
        timer.setPreset(Number(key.dataset.seconds), true);
      });
    });

    // 5. Global Keyboard Shortcuts
    window.addEventListener('keydown', (e) => {
      const activeInDrum = document.activeElement && document.activeElement.classList.contains('drum-group');

      if (e.code === 'Space') {
        e.preventDefault();
        controls.btnMaster.click();
      } else if (e.key === 'Escape') {
        if (timer.mode !== 'standby') {
          e.preventDefault();
          timer.abort();
        }
      } else if ((e.key === 'r' || e.key === 'R') && !activeInDrum) {
        e.preventDefault();
        controls.btnReset.click();
      }
    });
  }

  Curfew.attachInputHandlers = attachInputHandlers;
})();
