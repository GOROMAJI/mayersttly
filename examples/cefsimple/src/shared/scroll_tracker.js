(function (report, target) {
    "use strict";
    // Native callback stays in this closure. No new window API or history payload.
    let last = -Infinity, timer, previousY, previousSpa;
    function publish() {
        timer = undefined;
        const y = Math.max(0, Math.min(2147483647, Math.round(window.scrollY)));
        let spa = false;
        try { spa = history.state !== null; } catch {}
        if (previousY === y && previousSpa === spa) return;
        previousY = y;
        previousSpa = spa;
        last = performance.now();
        report(y, spa);
    }
    function schedule() {
        if (timer !== undefined) return;
        const remaining = 500 - (performance.now() - last);
        if (remaining <= 0) publish();
        else timer = setTimeout(publish, Math.ceil(remaining));
    }
    if (target >= 0) {
        try { window.scrollTo({left: 0, top: target, behavior: "instant"}); } catch {}
    }
    publish();
    for (const event of ["scroll", "popstate", "hashchange", "pageshow"])
        window.addEventListener(event, schedule, {passive: true});
    window.navigation?.addEventListener("currententrychange", schedule);
    document.addEventListener("visibilitychange", schedule);
})
