import {
  SvelteComponent,
  append,
  attr,
  destroy_each,
  detach,
  element,
  ensure_array_like,
  init,
  insert,
  listen,
  noop,
  safe_not_equal,
  set_data,
  set_input_value,
  text,
  toggle_class
} from "svelte/internal";

function get_each_context(ctx, list, i) {
  const child = ctx.slice();
  child[6] = list[i];
  return child;
}

function create_each_block(ctx) {
  let div, span, t0, button, t1, dispose;
  let item = ctx[6];

  return {
    c() {
      div = element("div");
      span = element("span");
      t0 = text(item.text);
      button = element("button");
      t1 = text("Delete");
      attr(span, "id", "stoggle-" + item.id);
      toggle_class(span, "done", item.done);
      attr(button, "id", "sdel-" + item.id);
      attr(button, "type", "button");
      attr(button, "class", "danger");
      attr(div, "class", "item");
    },
    m(target, anchor) {
      insert(target, div, anchor);
      append(div, span);
      append(span, t0);
      append(div, button);
      append(button, t1);
      dispose = [
        listen(span, "click", () => ctx[4](ctx[6].id)),
        listen(button, "click", () => ctx[5](ctx[6].id))
      ];
    },
    p(new_ctx, dirty) {
      ctx = new_ctx;
      item = ctx[6];
      if (dirty & 1) {
        set_data(t0, item.text);
        attr(span, "id", "stoggle-" + item.id);
        toggle_class(span, "done", item.done);
        attr(button, "id", "sdel-" + item.id);
      }
    },
    d(detaching) {
      if (detaching) detach(div);
      for (const fn of dispose) fn();
    }
  };
}

function create_fragment(ctx) {
  let card, h1, t0, t1, t2, form, input, btn, t3, listDiv, dispose;
  let each_value = ensure_array_like(ctx[0]);
  let each_blocks = [];
  for (let i = 0; i < each_value.length; i += 1) {
    each_blocks[i] = create_each_block(get_each_context(ctx, each_value, i));
  }

  return {
    c() {
      card = element("div");
      h1 = element("h1");
      t0 = text("Svelte Tasks (");
      t1 = text(ctx[2]);
      t2 = text(" left)");
      form = element("form");
      input = element("input");
      btn = element("button");
      t3 = text("Add");
      listDiv = element("div");
      attr(h1, "id", "svelte-heading");
      attr(input, "id", "svelte-input");
      attr(input, "type", "text");
      attr(input, "placeholder", "Add Svelte task...");
      attr(btn, "id", "svelte-add");
      attr(btn, "type", "submit");
      attr(form, "class", "row");
      attr(listDiv, "id", "svelte-list");
      attr(card, "class", "card");
      for (let i = 0; i < each_blocks.length; i += 1) each_blocks[i].c();
    },
    m(target, anchor) {
      insert(target, card, anchor);
      append(card, h1);
      append(h1, t0);
      append(h1, t1);
      append(h1, t2);
      append(card, form);
      append(form, input);
      set_input_value(input, ctx[1]);
      append(form, btn);
      append(btn, t3);
      append(card, listDiv);
      for (let i = 0; i < each_blocks.length; i += 1) each_blocks[i].m(listDiv, null);
      dispose = [
        listen(input, "input", (e) => ctx[7](e.target.value)),
        listen(form, "submit", (e) => { e.preventDefault(); ctx[3](); })
      ];
    },
    p(ctx, [dirty]) {
      if (dirty & 4) set_data(t1, ctx[2]);
      if (dirty & 2 && input.value !== ctx[1]) set_input_value(input, ctx[1]);
      if (dirty & 1) {
        each_value = ensure_array_like(ctx[0]);
        let i;
        for (i = 0; i < each_value.length; i += 1) {
          const child_ctx = get_each_context(ctx, each_value, i);
          if (each_blocks[i]) {
            each_blocks[i].p(child_ctx, dirty);
          } else {
            each_blocks[i] = create_each_block(child_ctx);
            each_blocks[i].c();
            each_blocks[i].m(listDiv, null);
          }
        }
        for (; i < each_blocks.length; i += 1) each_blocks[i].d(1);
        each_blocks.length = each_value.length;
      }
    },
    i: noop,
    o: noop,
    d(detaching) {
      if (detaching) detach(card);
      destroy_each(each_blocks, detaching);
      for (const fn of dispose) fn();
    }
  };
}

function instance($$self, $$props, $$invalidate) {
  let items = [
    { id: 1, text: "Test Svelte runtime", done: false },
    { id: 2, text: "Verify Svelte updates", done: true }
  ];
  let draft = "";
  let nextId = 3;
  let remaining = 1;

  function addItem() {
    const t = draft.trim();
    if (!t) return;
    $$invalidate(0, items = [...items, { id: nextId++, text: t, done: false }]);
    $$invalidate(1, draft = "");
  }

  function toggleItem(id) {
    $$invalidate(0, items = items.map((x) => (x.id === id ? { ...x, done: !x.done } : x)));
  }

  function deleteItem(id) {
    $$invalidate(0, items = items.filter((x) => x.id !== id));
  }

  function setDraft(v) {
    $$invalidate(1, draft = v);
  }

  $$self.$$.update = () => {
    if ($$self.$$.dirty & 1) {
      $$invalidate(2, remaining = items.filter((x) => !x.done).length);
    }
  };

  return [items, draft, remaining, addItem, toggleItem, deleteItem, null, setDraft];
}

class App extends SvelteComponent {
  constructor(options) {
    super();
    init(this, options, instance, create_fragment, safe_not_equal, {});
  }
}

new App({ target: document.getElementById("app") });
