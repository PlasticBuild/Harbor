(() => {
    if (window !== top || location.origin !== 'https://www.youtube.com') return;
    let tip, shownFor, current, elapsed = 0;
    setInterval(() => {
        const video = location.pathname === '/watch' && new URL(location.href).searchParams.get('v');
        const error = video && document.querySelector('#movie_player .ytp-error-content-wrap');
        const failed = error && error.getClientRects().length && /refresh or try again later/i.test(error.innerText);
        if (current !== video) {
            current = video;
            elapsed = 0;
        }
        const media = video && document.querySelector('#movie_player video');
        if (media && !failed && !media.ended && Number.isFinite(media.duration) &&
            !media.closest('.ad-showing') && media.currentTime > 0) elapsed = media.currentTime;
        if (failed && !media?.closest('.ad-showing') && elapsed >= 5 && /^[\w-]{11}$/.test(video)) {
            try {
                const key = 'harbor.retry.' + video;
                const previous = Number(sessionStorage.getItem(key));
                if (!previous || elapsed >= previous + 10) {
                    sessionStorage.setItem(key, String(elapsed));
                    const url = new URL(location.href);
                    url.searchParams.set('t', Math.floor(elapsed) + 's');
                    if (document.fullscreenElement) {
                        sessionStorage.setItem('harbor.restore', JSON.stringify([video, Date.now()]));
                        const before = location.href;
                        const resume = () => {
                            if (location.href === before && error.isConnected) location.replace(url.href);
                        };
                        document.exitFullscreen().then(resume, resume);
                    } else {
                        location.replace(url.href);
                    }
                    return;
                }
            } catch {}
        }
        const page = failed ? video : location.pathname === '/' ? 'home' : null;
        if (!page || !document.body || !document.querySelector('ytd-masthead a[href*="accounts.google.com"]')) {
            tip?.remove();
            shownFor = null;
            return;
        }
        if (shownFor === page) return;
        shownFor = page;
        tip?.remove();
        const box = document.createElement('div');
        box.textContent = (failed ? 'Playback stopped. Try signing in.' : 'Sign in to YouTube or keep watching signed out.') +
            ' End the TV session, then open Harbor → Sign in to streaming services → YouTube on your PC.';
        box.style.cssText = 'position:fixed;bottom:24px;left:12%;right:12%;z-index:2147483647;padding:18px;border-radius:12px;background:#132431;color:#a5fff3;font:21px/1.35 sans-serif;pointer-events:none';
        document.body.append(box);
        tip = box;
        if (!failed) setTimeout(() => box.remove(), 10000);
    }, 250);
})();
