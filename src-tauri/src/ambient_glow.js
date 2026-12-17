    // Ambient glow: the playing video's own picture, blurred, behind it. The frame is drawn at
    // 32 by 18 pixels into a canvas that the page shows as it is: nothing is read back for the
    // picture, so a video from another site is fine. The frame is read back only to tell whether
    // it holds still, and that read is refused for a video from another site: then the glow just
    // keeps moving at the fast rate.
    var GLOW_W = 32;
    var GLOW_H = 18;
    var GLOW_MOVING_MS = 100; // ten frames a second while the picture moves
    var GLOW_STILL_MS = 1000; // once a second while it holds still
    var GLOW_STILL = 2; // mean change per channel, out of 255, under which a frame is still
    var GLOW_SPREAD = 0.2; // of the video's size: how far the glow reaches past each edge
    var GLOW_BLUR = 40; // px
    var GLOW_OPACITY = 0.6;
    var GLOW_MIN_SHORT = 600; // px on the short side: a touch screen smaller than a tablet is a phone

    // On when chosen, and on a desktop (a fine pointer) or a tablet (a coarse pointer and a screen
    // at least GLOW_MIN_SHORT on its short side). A phone gets none.
    function glowActive(chosen, shortSide, finePointer) {
        return !!chosen && (!!finePointer || shortSide >= GLOW_MIN_SHORT);
    }

    // Mean change per colour channel between two frames read back as RGBA bytes, out of 255.
    function glowChange(prev, next) {
        var sum = 0;
        for (var i = 0; i < next.length; i += 4) {
            sum += Math.abs(next[i] - prev[i]) + Math.abs(next[i + 1] - prev[i + 1]) +
                Math.abs(next[i + 2] - prev[i + 2]);
        }
        return sum / ((next.length / 4) * 3);
    }

    // The box the glow fills: the video's box, grown by the spread on every side.
    function glowBox(rect, spread) {
        var padX = rect.width * spread;
        var padY = rect.height * spread;
        return {
            left: rect.left - padX,
            top: rect.top - padY,
            width: rect.width + padX * 2,
            height: rect.height + padY * 2
        };
    }

    // A glow for one page: sync(video) shows it behind that video while the video plays, and
    // sync(null) takes it away, canvas and timers and listeners with it.
    function createAmbientGlow() {
        var canvas = null;
        var ctx = null;
        var video = null;
        var timer = 0;
        var last = null; // the previous frame read back, to tell whether the picture holds still
        var still = false;
        var readable = true; // false once a frame can not be read back

        function build() {
            canvas = document.createElement('canvas');
            canvas.width = GLOW_W;
            canvas.height = GLOW_H;
            canvas.setAttribute('aria-hidden', 'true');
            canvas.style.cssText = 'position:fixed;z-index:-1;pointer-events:none;' +
                'filter:blur(' + GLOW_BLUR + 'px);opacity:' + GLOW_OPACITY;
            ctx = canvas.getContext('2d');
            document.body.appendChild(canvas);
            window.addEventListener('scroll', place, { capture: true, passive: true });
            window.addEventListener('resize', place, { passive: true });
        }

        function playing() {
            return !!video && video.isConnected && !video.paused && !video.ended && !document.hidden;
        }

        function place() {
            var box = glowBox(video.getBoundingClientRect(), GLOW_SPREAD);
            canvas.style.left = box.left + 'px';
            canvas.style.top = box.top + 'px';
            canvas.style.width = box.width + 'px';
            canvas.style.height = box.height + 'px';
        }

        function step() {
            timer = 0;
            if (!playing()) {
                canvas.style.display = 'none';
                return;
            }
            canvas.style.display = '';
            place();
            try {
                ctx.drawImage(video, 0, 0, GLOW_W, GLOW_H);
            } catch (_) {}
            if (readable) {
                try {
                    var data = ctx.getImageData(0, 0, GLOW_W, GLOW_H).data;
                    still = !!last && glowChange(last, data) < GLOW_STILL;
                    last = data;
                } catch (_) {
                    readable = false;
                    last = null;
                    still = false;
                }
            }
            timer = window.setTimeout(step, still ? GLOW_STILL_MS : GLOW_MOVING_MS);
        }

        function release() {
            if (timer) window.clearTimeout(timer);
            if (canvas) {
                window.removeEventListener('scroll', place, { capture: true });
                window.removeEventListener('resize', place);
                if (canvas.parentNode) canvas.parentNode.removeChild(canvas);
            }
            timer = 0;
            canvas = null;
            ctx = null;
            video = null;
            last = null;
            still = false;
            readable = true;
        }

        function sync(next) {
            if (!next) {
                release();
                return;
            }
            if (!canvas) build();
            if (next !== video) {
                video = next;
                last = null;
                still = false;
            }
            if (!timer) step();
        }

        return { sync: sync, release: release };
    }
