import { createApp, ref, computed } from "vue";

const App = {
  setup() {
    const items = ref([
      { id: 1, text: "Test Vue 3 reactivity", done: false },
      { id: 2, text: "Verify v-for keyed list", done: true }
    ]);
    const draft = ref("");
    const nextId = ref(3);
    const remaining = computed(() => items.value.filter((x) => !x.done).length);

    function addItem() {
      const text = draft.value.trim();
      if (!text) return;
      items.value.push({ id: nextId.value++, text, done: false });
      draft.value = "";
    }

    function toggleItem(id) {
      const it = items.value.find((x) => x.id === id);
      if (it) it.done = !it.done;
    }

    function deleteItem(id) {
      items.value = items.value.filter((x) => x.id !== id);
    }

    return { items, draft, remaining, addItem, toggleItem, deleteItem };
  },
  template: `
    <div class="card">
      <h1 id="vue-heading">Vue 3 Tasks ({{ remaining }} left)</h1>
      <form class="row" @submit.prevent="addItem">
        <input id="vue-input" type="text" :value="draft" @input="draft = $event.target.value" placeholder="Add Vue task..." />
        <button id="vue-add" type="submit">Add</button>
      </form>
      <div id="vue-list">
        <div v-for="it in items" :key="it.id" class="item">
          <span :id="'vtoggle-' + it.id" :class="{ done: it.done }" @click="toggleItem(it.id)">{{ it.text }}</span>
          <button :id="'vdel-' + it.id" type="button" class="danger" @click="deleteItem(it.id)">Delete</button>
        </div>
      </div>
    </div>
  `
};

createApp(App).mount("#app");
