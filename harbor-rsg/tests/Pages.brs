sub main()
    d=readHtml(demoSource(),"")
    if d.title<>"Tonight on Harbor" or d.ran<>1 or d.skipped<>0 then print "FAIL title and execution"
    if d.rows[0].label<>"Short picks" or d.rows[1].label<>"Orbit + North" or d.rows[2].label<>"2 titles / 50 minutes" then print "FAIL rendered rows"
    if d.removed<>1 or d.rows.count()<>4 then print "FAIL ad link"
    off=readHtml(demoSource(),"",false)
    if off.title<>"Static catalog" or off.rows[0].label<>"Original text" or off.ran<>0 then print "FAIL disabled JS"
    bad=readHtml("<title>First</title><p>Still here</p><script>document.title='Oops'; fetch('no');</script>","")
    if bad.title<>"First" or bad.skipped<>1 then print "FAIL partial write"
    mixed=readHtml("<script src='https://example.com/a.js'>document.title='bad'</script><script type='application/json'>{}</script><script>document.title='Final';</script>","")
    if mixed.title<>"Final" or mixed.ran<>1 or mixed.skipped<>2 then print "FAIL script type filter"
    injection=readHtml("<p id='p'>initial</p><script>document.getElementById('p').textContent='<a href=/new>hello</a>';</script>","https://example.com/")
    if injection.rows[0].url<>"" or injection.rows[0].label<>"<a href=/new>hello</a>" then print "FAIL text became a link"
    if mediaKind("https://example.com/clip.MP4?x=1")<>"mp4" then print "FAIL MP4"
    if mediaKind("https://example.com/list.m3u8")<>"hls" then print "FAIL HLS"
    if mediaKind("https://example.com/web?video=movie.mp4")<>"" or mediaKind("http://example.com/test.mp4")<>"" then print "FAIL video false positive"
    if jsRun(string(2050,"x")).err="" then print "FAIL oversized script"
    print "PAGE TESTS COMPLETE"
end sub