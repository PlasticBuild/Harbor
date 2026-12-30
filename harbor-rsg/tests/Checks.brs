sub main()
    u="https://example.com/read/start"
    if searchAction("/find",u)<>"https://example.com/find" then print "FAIL relative search"
    if searchAction("",u+"?prior")<>u then print "FAIL self search"
    if searchAction("//other.example.com/search",u)<>"" then print "FAIL cross-host search"
    if searchAction("http://example.com/",u)<>"" then print "FAIL insecure search"
    if searchURL(u,"q","a%20%26%3F%2B1")<>u+"?q=a%20%26%3F%2B1" then print "FAIL search URL"
    if searchURL(u,"q","a&bad=1")<>"" then print "FAIL unescaped input"
    if searchURL(u,"password","x")<>"" then print "FAIL private field"
    cases=[
      ["../news","https://example.com/news"],
      ["/abc","https://example.com/abc"],
      ["//other.example.org/a","https://other.example.org/a"],
      ["?x=4&amp;y=5","https://example.com/read/start?x=4&y=5"],
      ["#top",""],["http://example.com/",""],["javascript:void(0)",""],
      ["https://a.doubleclick.net/news",""],["https://doubleclick.net",""],
      ["https://notdoubleclick.net","https://notdoubleclick.net/"],
      ["https://ads.hulu.com/video",""],["https://www.hulu.com","https://www.hulu.com/"],
      ["https://127.0.0.1/",""],["https://name@example.com/",""],["https://example.com:8443/",""]
    ]
    for each pair in cases
        actual=address(pair[0],u)
        if actual<>pair[1] then print "FAIL ";pair[0];" -> ";actual
    end for
    sample="<html><head><title>Sample</title></head><body><h1>Story</h1><script>alert(123)</script><form>Login</form><p>Text &amp; words</p><a href='//sub.doubleclick.net'>Unwanted</a><a href=""../more"">More</a></body></html>"
    pg=readHtml(sample,u)
    if pg.title<>"Sample" or pg.rows.count()<>3 or pg.removed<>1 then print "FAIL page structure"
    if pg.rows[1].label<>"Text & words" then print "FAIL entity decoding"
    if pg.rows[2].url<>"https://example.com/more" then print "FAIL href"
    if address("example.com","")<>"https://example.com/" then print "FAIL direct entry"
    home=startPage()
    if home.rows.count()<>19 or home.rows[0].url<>"reader:rsg" then print "FAIL shortcuts"
    for each row in home.rows
        if row.url<>"reader:demo" and row.url<>"reader:rsg" and address(row.url,"")<>row.url then print "FAIL start URL ";row.url
    end for
    print "CHECKS COMPLETE"
end sub
