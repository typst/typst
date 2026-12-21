--- format-options-in-container paged ---
#block[
  // Error: 4-27 format set rules are not allowed inside of containers
  #set html(pretty: false)
]

--- format-options-span pdf ---
#set pdf(pages: 1)

// Error: 2-23 cannot enable tagged PDF and export a page range
#set pdf(tagged: true)

#set pdf(pretty: true)
