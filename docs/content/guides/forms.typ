#import "../../components/index.typ": docs-chapter, docs-table, short-or-long

#show: docs-chapter.with(
  title: "Forms Guide",
  route: "/guides/forms",
  description: "Not sure how to give your checkboxes their own style? Or how to allow your users to submit your form? This guide explains all you need to know about interactive forms in Typst.",
)

With interactive forms, you can create PDFs and web pages that can be filled out by others. Forms can be used for a wide range of applications, including collecting data in a business setting, creating a personal to-do list, and building an interactive web page. Typst provides you with the tools to create the form that best suits your needs, no matter if you plan to distribute it digitally via PDF, on a web page, or printed.

When distributing a document with forms as a PDF, users can open the file in their PDF reader, fill out the form, save the file, and then send it back to you. Most modern PDF readers support interactive forms, including the built-in readers of all major web browsers. Certain readers also support features such as submitting the completed form directly from the PDF. Check the @form:compatibility[compatibility table] in the forms reference page for a detailed overview of reader support.

Furthermore, when distributing a form as part of a web page, you can let users submit the form directly on your website, without having to share files out-of-band. Typst's forms can be natively exported to HTML in addition to PDF, and work out-of-the-box for most use cases. Whenever you need more flexibility, you can always use HTML elements explicitly via the @html module.

This guide takes you through a few of the most common questions you may have when adding an interactive form to your document with Typst. Feel free to skip to the section most relevant to you --- we designed this guide to be read out of order.

If you want to look up a detail of how forms or form fields work, you should also @form[check out their reference page].

= #short-or-long[Form Fields][Which form fields does Typst support?] <form-fields>
Typst has support for five kinds of form fields where users can enter information, plus an actionable push button. The suitability of each field kind depends on which type of data you want to collect and in which medium you want to distribute your form.

- *@form.checkbox[Checkbox]:* Select between two options, for example "yes" and "no". Checkboxes are suited for when a user needs to perform a binary choice. They work great digitally and in print.
  ```preview
  #form[
    #set align(center)
    #grid(
      columns: 2,
      gutter: 2em,
      form.checkbox(),
      form.checkbox(checked: true),
    )
  ]
  ```

- *@form.radio-group[Radio]:* Select at most one option among multiple. Radio groups and buttons are suited for when the user needs to make an exclusive choice. They work great digitally, but do not prevent users from selecting multiple options in print.
  ```preview
  #form[
    #show form.radio: box
    #set align(center + horizon)
    #show grid.cell: set align(horizon)
    #form.radio-group(selected: <blue>)[
      #grid(
        columns: (1fr, 1fr, 1fr),
        gutter: 2em,
        [#form.radio() Red],
        [#form.radio() Green],
        [#form.radio() <blue> Blue],
      )
    ]
  ]
  ```

- *@form.textbox[Textbox]:* Write free-form text. Textboxes are ideal for when you need the user to provide arbitrary text, no matter the length. Typst supports both single-line and multi-line textboxes, as well as a fixed-width variant exclusive to PDF that is ideal for structured data such as ID numbers. Textboxes work great both digitally and in print.
  ```preview
  #form[
    #set form.textbox(width: 100%)
    #form.label(<name>)[Name:]
    #form.textbox() <name>

    #form.label(<about>)[About:]
    #form.textbox(kind: "multi-line") <about>

    #form.label(<id>)[ID number:]
    #form.textbox(
      kind: "fixed-width",
      max-length: 9,
    ) <id>
  ]
  ```

- *@form.choice[Choice]:* Select one or more options from a list. When only a single choice is allowed, this field kind is displayed as a dropdown. For multiple choices, it is displayed as a listbox instead. Choice fields work great digitally, although with limited styling options in PDF. When printed, they do not work. Consider using checkboxes or radio buttons instead if you need to print your form or want more control over styles.
  ```preview
  #let options = ("Red", "Green", "Blue")
  #set form.choice(options: options, width: 100%)
  #form[
    #grid(
      columns: 2,
      gutter: 2em,
      [
        Dropdown:
        #form.choice(value: "Blue")
      ],
      [
        Listbox:
        #form.choice(multiple: true, value: ("Green", "Blue"))
      ],
    )
  ]
  ```

- *@form.signature[Signature]:* Digitally sign the document and the form. Signature fields allow the user to visually and, in some cases, cryptographically sign the contents of the document, attesting its validity. Only certain PDF readers support signature fields and digital signatures --- check the @form:compatibility[compatibility table] for full details. Signature fields are not supported in HTML, but enable manual signatures when printed.
  ```preview
  #form[
    #set form.signature(width: 100%)
    #form.label(<sig>)[Gilbert Glorbo, GlorboCorp]
    #form.signature() <sig>
  ]
  ```

- *@form.button[Button]:* Perform an action when clicked, for example submitting or resetting a form. When distributing your form via a web page, you can also use custom JavaScript to perform a custom action instead. Button actions can only be performed digitally, never in print.
  ```preview
  #set align(center)
  #form[
    #grid(
      columns: 2,
      gutter: 2em,
      form.button[Submit],
      form.button[Reset],
    )
  ]
  ```

You can mix and match different field kinds within the same form according to your needs. However, not all PDF readers fully support all field kinds. If you are planning to distribute your form as a PDF and have no control over which reader your PDF form will be filled out in, consider using only well-supported field kinds such as checkboxes, radio buttons, and textboxes. See the @form:compatibility[compatibility table] for more information.

= #short-or-long[Basic Forms][How to create a basic form?] <basic-forms>
In order to create a form in Typst, use the @form[`form` function]. Next, you need to add fields to your form. For this example, let's say we want to ask the user for their name.

```example
#form[
  #form.label(<name>)[What is your name?]
  #form.textbox() <name>
]
```

This example shows how to create a form with a single field and label. The only required argument of the `form` function is the form's content, which is passed as a @content[content block] using square brackets here.

The first element in the form's content is a @form.label. This element is different from and serves a different purpose than the @label[`label` function] and its dedicated angle-brackets syntax (`{<name>}`). The `label` function is used to mark elements in Typst, which can later be referenced, while the form field's label is a visible description of a form field that is also used to provide an alternative description for users of Assistive Technology. While not strictly required, we recommend associating a `form.label` element with every form field in your document. The `form.label` takes two required arguments: A label to associate it with the form field it describes and the description of that form field. In this example, the former is the label `{<name>}` and the latter is the content block `{[What is your name?]}`.

The second element in the form's content is a @form.textbox. This is a form field that accepts free-form text, which is ideal for our example since the user can fill out their name there. The `form.textbox` function has no required arguments. The textbox has the `{<name>}` label attached to it, so that it can be described by the form field's label that precedes it.

After having created your first form, you can now explore other kinds of fields such as @form.checkbox[checkboxes], @form.radio-group[radio groups], @form.choice[choice fields], and @form.signature[signature fields].

= #short-or-long[Positioning][How to place fields next to text?] <positioning>
All form fields are block-level elements and, as such, cannot directly occur inside of a @par[paragraph]. We can use the @box[`box` function] to change this behavior and integrate a form field into a paragraph:

```example
#form[
  #box(form.checkbox())
  This text is next to the checkbox
]
```

In practice, the `box` turns the checkbox into an inline element, and places it next to the subsequent text. However, having to wrap every form field in a @box can get burdensome when you have a dozen or more form fields. To ease this, we can use a show rule for the checkbox:

```example
#show form.checkbox: box

#form[
  #form.checkbox()
  This text is next to the checkbox

  #form.checkbox(checked: true)
  So is this one
]
```

With this show rule, all checkboxes in the document will be placed inline. This works for other fields kinds too.

There are also other alternatives for placing form fields next to text. For instance, you can use the @grid[`grid` function] to align checkboxes and their labels in a 2-column grid:

```example
= Room Booking

#form[
  Which periods would you like to book the room for?

  #grid(
    columns: 2,
    gutter: 0.4em,
    align: horizon,
    [#form.checkbox() <morning>],   form.label(<morning>)[Morning],
    [#form.checkbox() <afternoon>], form.label(<afternoon>)[Afternoon],
    [#form.checkbox() <evening>],   form.label(<evening>)[Evening],
  )
]
```

This example shows how to create a form with three checkboxes, their labels, and surrounding text, horizontally aligning the checkboxes with their respective labels using a grid.

Here, we pass three named arguments to the @grid function call, setting the number of columns to two, adding `{0.4em}` of spacing between each grid cell, and @alignment[aligning] each cell's content at its vertical center. Then, we pass positional arguments with the checkboxes and their @form.label[form labels]. Since it is not possible to attach a label to an element in code mode, we change to markup mode with square brackets `[]` when passing the checkboxes as arguments (as in `[#form.checkbox() <morning>]`). This is not needed for @form.label, so those arguments are passed directly in code mode, omitting the `#` character.

For more details about tables and grids, see the @guides:tables[Table Guide].

= #short-or-long[Styling][How to change the appearance of form fields?] <styling>
While Typst provides a default appearance for each field type, it also gives you the tools to customize it as you see fit using @reference:styling:show-rules[show rules]. Please note that not all PDF readers will respect the styles you define under all circumstances, as they may overlay or replace each form field with their own custom elements. If you have no control over which PDF reader will be used to fill out your form, you should always plan around your styles being ignored. See the @form:compatibility[compatibility table] for more information.

To reflect their interactive nature, all fields contain one or more @form.widget[`form.widget` pseudo-elements]. These pseudo-elements are always present in the PDF Typst emits, but may not be visible at all times. For example, a checkbox has a widget for when it is checked and another for when it is unchecked, but the two are never visible simultaneously.

The existence of widgets allows the various states of each field to be styled through show rules, even if those states are not active when the document is created. For example, to write a show rule for the checked state of a checkbox, you can create a nested show rule as demonstrated below:

```typ
#show form.checkbox: it => {
  show form.widget.where(checked: true): // ... your code here
  it
}
```

Since we only want to apply this show rule to widgets inside of checkboxes and not for other field kinds, we use a nested show rule. The outer show rule is for @form.checkbox, which has a function after the colon. This function receives the checkbox element as its only argument (named `it` here). In the body of the function we apply the inner show rule, targeting the widgets where the checkbox is checked. Then, we return the checkbox element, `it`, unchanged.

In the next subsections, you can find more details about how to customize each form field kind.

== #short-or-long[Buttons][How to customize a button?] <styling-button>
By default, the @form.button.body[button's body] is placed inside of a @rect[rectangle element] in each of its @form.widget[widgets]. You might, however, want to remove this rectangle and use a different shape or none at all. Or, alternatively, you might want to customize the rectangle's @rect.fill[fill color] or @rect.radius[round its corners]. With show and set rules, you can decide how buttons look.

```example
>>> #form[
#form.button[Click me!]

#show form.button: it => {
  show form.widget: block(inset: 5pt, it.body)
  it
}

#form.button[Click me!]
>>> ]
```

In this example, we replaced the rectangle in the default show rule with a @block. This block has an @block.inset[`inset`] of `{5pt}` to avoid cutting off parts of the text, since all widgets are @block.clip[clipped].

Instead of replacing the rectangle, you can also use @reference:styling:show-rules[show-set rules] to customize the existing one. Notably, we no longer need a nested show rule to target the widgets, as they will inherit the set rule from the button:

```example
>>> #set page(width: 100pt)
>>> #set align(center)
>>> #form[
#show form.button: set text(
  font: "IBM Plex Sans",
  fill: white,
  weight: "medium",
)
#let stroke-thickness = .08em
#let outset = -stroke-thickness / 2
#show form.button: set rect(
  fill: eastern,
  stroke: stroke-thickness + eastern
    .darken(30%)
    .desaturate(30%),
  outset: outset,
  inset: (x: 1em, y: .75em),
  radius: 0.5em,
)

#form.button[Click me!]
>>> ]
```

Through the set rules, we have changed the text's font, fill color, and weight, as well as the rectangle's fill color, stroke, inset, and corner radius. We have also changed its @rect.outset[outset] to avoid part of the stroke being cut off due to @block.clip[clipping]: inside a widget, it should be set to the negative half of the stroke's thickness.

Additionally, you might want to add an interactive feel to the buttons by changing their fill color when a user hovers their cursor over them. As buttons contain widgets with different states, you can write a show rule that only targets the hovered state:

```typ
#show form.button: it => {
  set rect(..) // previous set rule
  show form.widget.where(state: "hovered"): set rect(fill: aqua.darken(10%))
  it
}
```

However, keep in mind that not all PDF readers support different appearances when hovering or clicking (down). Please refer to the @form:compatibility[compatibility table].

The button element has a total of 3 states which can be customized through show rules with the appropriate selector:

#docs-table(
  table.header[State][Selector],
  [Normal],
  `{form.widget.where(state: "normal")}`,
  [Hovered],
  `{form.widget.where(state: "hovered")}`,
  [Down],
  `{form.widget.where(state: "down")}`,
)

== #short-or-long[Checkboxes & Radio][How to customize a checkbox or radio button?] <styling-checkbox-radio>
By default, a checkbox is shown as an empty square when unchecked, and as a square with a `{sym.checkmark}` symbol inside when checked. Meanwhile, radio buttons are shown as a circle with another filled circle inside when selected and as an empty circle otherwise. Let's go through a few examples of how you could alter this default appearance using show rules.

```example
>>> #form[
#form.checkbox(checked: true)

#show form.checkbox: it => {
  show sym.checkmark: sym.crossmark
  it
}

#form.checkbox(checked: true)
>>> ]
```

In this first example, we use a text show rule to replace the checkmark symbol with a crossmark symbol. Since we only want to apply this replacement inside of checkboxes and not for the entire document, we use a nested show rule. The outer show rule is for @form.checkbox. It is defined through a function after the colon. This function receives the checkbox element as its only argument (named `it` here). In the body of the function, we apply the inner show rule, replacing the symbol with the one we want. Then, we return the element itself unchanged.

Instead of switching out the checkmark symbol, we could also replace the entire checkbox with content of our choice for each of its states.

```example
>>> #form[
#show form.checkbox: it => {
  show form.widget: set text(0.7em)
  show form.widget.where(checked: false): emoji.crossmark
  show form.widget.where(checked: true): emoji.checkmark.box
  it
}

#form.checkbox()
#form.checkbox(checked: true)
>>> ]
```

Here, we again have a nested show rules, which define the content for each state of the checkbox. The first show rule reduces the text size on all widgets so that the emojis fit inside the checkbox. Then, each of the other inner show rules uses a @function.where[`where` selector] to target only the widgets where the checkbox is unchecked or checked, respectively. In the first inner show rule, we tell Typst to display the crossmark emoji when the checkbox is unchecked, while in the second we tell it to display the checkmark box emoji when checked.

Alternatively, you might just want to customize the existing elements, for example changing the background of the checkbox between red and green depending on whether it is checked. For this, you can instead use a show-set rule.

```example
>>> #form[
#show form.checkbox: it => {
  show form.widget.where(checked: false): set rect(fill: red.lighten(50%))
  show form.widget.where(checked: true): set rect(fill: green.lighten(50%))
  it
}

#form.checkbox()
#form.checkbox(checked: true)
>>> ]
```

In this example, we use two nested show-set rules to change the fill color of the rectangle of the checkbox. Just like in the previous example, we individually target the unchecked and checked widgets using a @function.where[`where` selector]. For the unchecked state, we set the background color to a shade of red, while for the checked state we set it to a shade of green.

Everything explained in this sub-section can also be applied to radio buttons:

```example
>>> #form[
#show form.radio: it => {
  show form.widget.where(checked: false): set circle(fill: red.lighten(50%))
  show form.widget.where(checked: true): set circle(fill: green.lighten(50%))
  it
}

#form.radio-group(selected: <selected>)[
  #form.radio()
  #form.radio() <selected>
]
>>> ]
```

Here, we do the same as before, but for radio buttons instead. Since the radio button's default show rule uses a circle instead of a rectangle, we modified the show-set rule to set the fill color of @circle instead. Likewise, we changed the outer show rule to select @form.radio instead.

Both the checkbox and the radio button elements have a total of 6 widgets which can be customized through show rules with the appropriate selector:

#docs-table(
  table.header[Checked][State][Selector],
  [No],
  [_Any_],
  `{form.widget.where(checked: false)}`,
  [No],
  [Normal],
  `{form.widget.where(checked: false, state: "normal")}`,
  [No],
  [Hovered],
  `{form.widget.where(checked: false, state: "hovered")}`,
  [No],
  [Down],
  `{form.widget.where(checked: false, state: "down")}`,
  [Yes],
  [_Any_],
  `{form.widget.where(checked: true)}`,
  [Yes],
  [Normal],
  `{form.widget.where(checked: true, state: "normal")}`,
  [Yes],
  [Hovered],
  `{form.widget.where(checked: true, state: "hovered")}`,
  [Yes],
  [Down],
  `{form.widget.where(checked: true, state: "down")}`,
)

== #short-or-long[Textboxes][How to customize a textbox?] <styling-textbox>
By default, a single-line @form.textbox[textbox] is displayed with a bottom stroke only, while a multi-line or fixed-width textbox has a stroke on all sides. Additionally, a fixed-width textbox also has vertical separators between each character.

Let's assume you want to set a background color for the textbox or change its stroke. You can use a show-set rule for the rectangle inside the textbox:

```example
>>> #form[
>>> #set form.textbox(width: 100%)
#show form.textbox: set rect(
  fill: blue.transparentize(90%),
  stroke: 1pt + black,
)

#form.textbox(value: "Typst")
>>> ]
```

In this example, we use a show-set rule to change the fill color and stroke of the rectangle that is part of the textbox. Notably, and unlike in buttons, the rectangle is outside of the textbox's widget, and so *the show-set rule must target @form.textbox* and not @form.widget.#footnote[For buttons, checkboxes, and radio buttons, Typst renders the rectangle/circle decoration inside of the widget so that it can be styled differently across interactivity states. However, for textbox, choice, and signature fields this leads to the decoration being removed by PDF readers when filling out the form. For this reason, Typst renders the rectangle outside of the interactive widget for those. Note that a show-set rule on the form field itself will affect the decoration in either case, so this difference is rarely observable.] <fn-rect-widget>

Furthermore, you might want to change the font or the color of the text inputted into the textbox. While the styling opportunities are limited for free-form text, it is possible to set the @text.font[font], @text.fill[text color], @text.weight[text weight], @text.style[text style], @text.size[text size], and @alignment[horizontal alignment]. Most, but not all, PDF readers will respect these preferences. However, the font can only be partially customized: Typst will identify whether the current font is serif, sans-serif, or monospace, and pass on that information to the PDF reader. Some readers might also use their own fonts for non-Latin characters instead of the font you set.

```example
>>> #form[
>>> #set form.textbox(width: 100%)
#show form.textbox: set align(center)
#show form.textbox: set rect(
  stroke: (bottom: 1pt + eastern)
)
#show form.textbox: set text(
  font: "Mona Sans",
  size: 12pt,
  fill: eastern,
  weight: "bold",
)

#form.textbox(value: "Typst")
>>> ]
```

In this example, we use show-set rules for the @form.textbox element, changing not only the appearance of the default value (in this case, `{"Typst"}`), but also of any text a user writes into the textbox when filling out the form. The first show-set rule aligns the text in the center of the textbox instead of the left. The second sets the rectangle's bottom stroke's thickness to `{1pt}` and color to eastern. The last sets various text properties: The font to a sans-serif font, the size to `{12pt}`, the color to eastern, and the weight to bold.

== #short-or-long[Dropdowns & Listboxes][How to customize a dropdown or a listbox?] <styling-choice>
By default, a dropdown is displayed very similarly to a single-line textbox but with an extra arrow on its right-hand side (or left-hand side for right-to-left text). A listbox is displayed with all of its options @stack[stacked vertically]. Due to limitations in PDF, Typst has little control over how these fields look like and most readers will override them with their own styles as soon as they are interacted with.

Still, you can customize the fill and the stroke of the surrounding rectangle, just like with textboxes.

```example
>>> #form[
>>> #set form.choice(width: 100%)
#show form.choice: set rect(
  fill: blue.transparentize(90%),
  stroke: 1pt + black,
)

#let options = ("Chocolate", "Vanilla", "Raspberry", "Strawberry")
#form.choice(options: options, value: "Chocolate")
#form.choice(multiple: true, options: options, value: "Chocolate")
>>> ]
```

In this example, we use a show-set rule to change the fill color and stroke of the rectangle that is part of the dropdown and listbox fields. Similarly to textboxes, the rectangle is outside of the choice field's widget, and so *the show-set rule must target @form.choice* and not @form.widget.#footnote(<fn-rect-widget>)

= #short-or-long[Submission][How to allow users to submit a form?] <submission>
Forms created with Typst can be submitted directly from the medium you distribute them on, when configured accordingly. While all browsers support form submission on HTML pages, not all PDF readers do so for PDF documents, so please check the @form:compatibility[compatibility table] before proceeding.

To enable form submission, you need to define where to submit your form to, set the `name` of all fields you want to submit, and add a button that triggers the submission:

```example
>>> #set form.textbox(width: 100%)
#form(target: "https://example.com/submit")[
  #form.label(<f-name>)[First Name:]
  #form.textbox(name: "first-name") <f-name>

  #form.button(action: "submit")[Submit]
]
```

In this example, we first call the @form function with the @form.target[`target`] named argument set to the URL the form should be submitted to. The URL should point to a server that is capable of handling the form submission (more on that below). By default, Typst submits the form via a POST request, in the _Forms Data Format_ (FDF) if you are exporting to PDF, or as URL-encoded form data if exporting to HTML. We recommend keeping the default behavior for maximum compatibility, but you can @form.target[change the submission format] to better suit your needs.

Within the form, there are two forms fields, a textbox and a button, and a label describing the textbox. In the textbox, we configure the @form.textbox.name[`name`] argument to `{"first-name"}`. This string identifies the form field when submitting, so the receiving server can know which field has which value, and we highly recommend passing it for every field in your form. Note that the `name` argument is separate from the @label that is attached to the textbox: The former identifies the field on form submission, while the latter identifies it within Typst and is used to link it with a @form.label. See the @guides:forms:basic-forms[Basic Forms] section for further details on labels.

Finally, we call @form.button with two arguments: The @form.button.action[`action`] argument set to `{"submit"}`, and a positional argument containing the display text of the button. This creates a button that, when clicked, will submit the completed form to the URL indicated on @form.target. If you have multiple forms in your document, only the fields belonging to the same form as the clicked button will be submitted.

== #short-or-long[Handling Responses][How to handle form submissions and responses?] <submission-responses>
To receive form submissions, you need a web server that can handle the @form.target[format] your form is submitted in and eventually reply with the correct data.

If you distribute your form as part of a web page, your web server needs to handle the submitted data and reply with either a web page or a redirect to a separate page. Most common web server frameworks can handle submissions in the `application/x-www-form-urlencoded` and `multipart/form-data` formats. For further details on these formats, see #link("https://url.spec.whatwg.org/#application/x-www-form-urlencoded")[Section 5 of the WHATWG URL Living Standard] and #link("https://www.rfc-editor.org/info/rfc7578/")[RFC 7578], respectively.

If you instead distribute your form as a PDF document, some PDF readers will expect a response in FDF, while others will ignore whatever data you send back. Once again, see the @form:compatibility[compatibility table] for more details.

As an example of a submission in FDF, here is what a PDF reader would submit for a form with two fields, `foobar` and `foo.bar`:

```typ
#form(target: "https://example.com")[
  #form.textbox(name: "foobar", value: "this is the value of foobar")
  #form.checkbox(name: "foo.bar", checked: true)

  #form.button(action: "submit")[Submit]
]
```

```
%FDF-1.2
1 0 obj
<<
  /Type /Catalog
  /FDF <<
    /Fields [
      << /T (foobar) /V (this is the value of foobar) >>
      <<
        /T (foo)
        /Kids [
          << /T (bar) /V /Yes >>
        ]
      >>
    ]
    /ID [
      <355466766B7133722B787A594A4A4C59715836436E673D3D>
      <355466766B7133722B787A594A4A4C59715836436E673D3D>
    ]
  >>
>>
endobj
trailer
<< /Root 1 0 R >>
%%EOF
```

To correctly parse and construct FDF data, you might want to consult Section 12.7.8 of the #link("https://pdfa.org/resource/iso-32000-2/")[PDF 2.0 (ISO 32000-2:2020) specification]. As another example, here is a response that shows the message "Saved." to the user:

```
%FDF-1.2
1 0 obj
<< /FDF << /Status (Saved.) >> >>
endobj
trailer
<< /Root 1 0 R >>
%%EOF
```

This response must be sent with the `Content-Type` header set to `application/vnd.fdf`.
