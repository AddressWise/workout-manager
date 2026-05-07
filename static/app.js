const state = {
  exercises: [],
  plans: [],
  activeSession: null,
  builder: createBlankPlan(),
  notice: "",
  saving: false,
};

const appNode = document.querySelector("#app");
let renderToken = 0;

const app = {
  init,
  updatePlanField,
  updateDayName,
  startDayEditing,
  stopDayEditing,
  addDay,
  removeDay,
  toggleDay,
  addBlock,
  removeBlock,
  updateExerciseQuery,
  selectExercise,
  updateBlockField,
  stepBlockField,
  focusBuilder,
  savePlan,
  startWorkout,
  deletePlan,
  updateSessionSet,
  completeSession,
};

window.app = app;

init();

async function init() {
  registerServiceWorker();
  await Promise.all([loadExercises(), loadPlans(), loadActiveSession()]);
  render();
}

async function loadExercises() {
  state.exercises = await fetchJson("/api/exercises");
}

async function loadPlans() {
  state.plans = await fetchJson("/api/plans");
}

async function loadActiveSession() {
  state.activeSession = await fetchJson("/api/sessions/active");
}

function registerServiceWorker() {
  if ("serviceWorker" in navigator) {
    navigator.serviceWorker.register("/sw.js").catch(() => {});
  }
}

function createBlankPlan() {
  return {
    name: "",
    days: [createDay("Day 1")],
  };
}

function createDay(name) {
  return {
    id: uid(),
    name,
    expanded: true,
    editing: false,
    blocks: [createBlock("normal")],
  };
}

function createBlock(type) {
  return {
    id: uid(),
    type,
    exercises:
      type === "superset"
        ? [createExerciseSlot(), createExerciseSlot()]
        : [createExerciseSlot()],
  };
}

function createExerciseSlot() {
  return {
    exerciseId: "",
    query: "",
    sets: 3,
    reps: 10,
  };
}

function uid() {
  return Math.random().toString(36).slice(2, 10);
}

function updatePlanField(field, value) {
  state.builder[field] = value;
  render();
}

function updateDayName(dayId, value) {
  const day = findDay(dayId);
  if (!day) return;
  day.name = value;
  render();
}

function startDayEditing(dayId) {
  const day = findDay(dayId);
  if (!day) return;
  day.editing = true;
  render();
}

function stopDayEditing(dayId) {
  const day = findDay(dayId);
  if (!day) return;
  day.editing = false;
  if (!day.name.trim()) {
    day.name = "Untitled day";
  }
  render();
}

function addDay() {
  state.builder.days.forEach((day) => {
    day.expanded = false;
  });
  state.builder.days.push(createDay(`Day ${state.builder.days.length + 1}`));
  render();
}

function removeDay(dayId) {
  state.builder.days = state.builder.days.filter((day) => day.id !== dayId);
  if (!state.builder.days.length) {
    state.builder.days.push(createDay("Day 1"));
  }
  state.builder.days[0].expanded = true;
  render();
}

function toggleDay(dayId) {
  const day = findDay(dayId);
  if (!day) return;
  day.expanded = !day.expanded;
  render();
}

function addBlock(dayId, type) {
  const day = findDay(dayId);
  if (!day) return;
  day.expanded = true;
  day.blocks.push(createBlock(type));
  render();
}

function removeBlock(dayId, blockId) {
  const day = findDay(dayId);
  if (!day) return;
  day.blocks = day.blocks.filter((block) => block.id !== blockId);
  if (!day.blocks.length) {
    day.blocks.push(createBlock("normal"));
  }
  render();
}

function updateExerciseQuery(dayId, blockId, slotIndex, value) {
  const slot = findSlot(dayId, blockId, slotIndex);
  if (!slot) return;
  slot.query = value;
  if (!slot.exerciseId || slot.query !== getExerciseName(slot.exerciseId)) {
    slot.exerciseId = "";
  }
  render();
}

function selectExercise(dayId, blockId, slotIndex, exerciseId) {
  const slot = findSlot(dayId, blockId, slotIndex);
  if (!slot) return;
  slot.exerciseId = exerciseId;
  slot.query = getExerciseName(exerciseId);
  render();
}

function updateBlockField(dayId, blockId, slotIndex, field, value) {
  const slot = findSlot(dayId, blockId, slotIndex);
  if (!slot) return;
  slot[field] = field === "sets" || field === "reps" ? Number(value || 0) : value;
  render();
}

function stepBlockField(dayId, blockId, slotIndex, field, delta) {
  const slot = findSlot(dayId, blockId, slotIndex);
  if (!slot) return;
  const current = Number(slot[field] || 0);
  const next = Math.max(1, current + delta);
  slot[field] = next;
  render();
}

function focusBuilder() {
  document.querySelector("#builder-panel")?.scrollIntoView({ behavior: "smooth", block: "start" });
}

async function savePlan() {
  try {
    state.saving = true;
    render();
    const payload = {
      name: state.builder.name.trim(),
      notes: null,
      days: state.builder.days.map((day) => ({
        name: day.name.trim(),
        blocks: day.blocks.map((block) => ({
          type: block.type,
          exercises: block.exercises.map((slot) => ({
            exercise_id: slot.exerciseId,
            sets: Number(slot.sets),
            reps: String(Number(slot.reps)),
          })),
        })),
      })),
    };

    await fetchJson("/api/plans", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });

    state.builder = createBlankPlan();
    await loadPlans();
    flash("Workout plan saved.");
  } catch (error) {
    flash(error.message || "Unable to save workout plan.");
  } finally {
    state.saving = false;
    render();
  }
}

async function startWorkout(planId, dayId) {
  try {
    state.activeSession = await fetchJson(`/api/plans/${planId}/start`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ day_id: dayId }),
    });
    flash("Workout started.");
    render();
  } catch (error) {
    flash(error.message || "Unable to start workout.");
  }
}

async function deletePlan(planId) {
  try {
    await fetchJson(`/api/plans/${planId}`, { method: "DELETE" }, true);
    await loadPlans();
    flash("Workout plan removed.");
    render();
  } catch (error) {
    flash(error.message || "Unable to delete workout plan.");
  }
}

async function updateSessionSet(sessionId, setId) {
  const completed = Boolean(document.querySelector(`#set-complete-${setId}`)?.checked);
  const weightValue = document.querySelector(`#set-weight-${setId}`)?.value;
  const repsValue = document.querySelector(`#set-reps-${setId}`)?.value;

  try {
    state.activeSession = await fetchJson(`/api/sessions/${sessionId}/sets/${setId}`, {
      method: "PATCH",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        completed,
        weight_kg: weightValue === "" ? null : Number(weightValue),
        reps_done: repsValue === "" ? null : Number(repsValue),
      }),
    });
    render();
  } catch (error) {
    flash(error.message || "Unable to update set.");
  }
}

async function completeSession(sessionId) {
  try {
    await fetchJson(`/api/sessions/${sessionId}/complete`, {
      method: "POST",
    });
    state.activeSession = null;
    await loadActiveSession();
    flash("Workout completed.");
    render();
  } catch (error) {
    flash(error.message || "Unable to complete workout.");
  }
}

function findDay(dayId) {
  return state.builder.days.find((day) => day.id === dayId);
}

function findSlot(dayId, blockId, slotIndex) {
  const day = findDay(dayId);
  const block = day?.blocks.find((item) => item.id === blockId);
  return block?.exercises[slotIndex];
}

function getExerciseName(exerciseId) {
  return state.exercises.find((exercise) => exercise.id === exerciseId)?.name || "";
}

function matchingExercises(query) {
  const term = query.trim().toLowerCase();
  if (!term) return [];

  return state.exercises
    .filter((exercise) => {
      const haystack = [
        exercise.name,
        exercise.category,
        exercise.equipment || "",
        exercise.primary_muscles.join(" "),
      ]
        .join(" ")
        .toLowerCase();
      return haystack.includes(term);
    })
    .slice(0, 6);
}

function render() {
  const snapshot = captureViewState();
  const exerciseCount = state.exercises.length;
  const planCount = state.plans.length;
  const activeSets = state.activeSession
    ? state.activeSession.blocks.flatMap((block) =>
        block.exercises.flatMap((exercise) => exercise.sets),
      )
    : [];
  const completedSets = activeSets.filter((set) => set.completed).length;
  const progress = activeSets.length ? Math.round((completedSets / activeSets.length) * 100) : 0;

  appNode.innerHTML = `
    <div class="shell">
      ${state.notice ? `<div class="notice">${escapeHtml(state.notice)}</div>` : ""}

      <section class="hero">
        <p class="eyebrow">Cross-device workout manager</p>
        <h1>Simple workout planning, without the admin-panel look.</h1>
        <p class="hero-text">Create a plan in a clean top-to-bottom flow, save it, then start any day and log sets on mobile or desktop. Built as an installable PWA.</p>
        <div class="hero-actions">
          <button class="button primary" onclick="app.focusBuilder()">Create plan</button>
          <div class="hero-status">${state.activeSession ? `${progress}% of current workout complete` : "No active workout"}</div>
        </div>
        <div class="hero-stats">
          <div class="stat-card">
            <strong>${exerciseCount}</strong>
            <span>Exercises</span>
          </div>
          <div class="stat-card">
            <strong>${planCount}</strong>
            <span>Saved plans</span>
          </div>
          <div class="stat-card">
            <strong>${state.activeSession ? completedSets : 0}</strong>
            <span>${state.activeSession ? "Logged sets" : "Active sets"}</span>
          </div>
        </div>
      </section>

      ${state.activeSession ? `<section class="panel active-banner">${renderSession(progress)}</section>` : ""}

      <main class="main-grid builder-only">
        <section class="panel builder-panel" id="builder-panel">
          <div class="panel-header">
            <div>
              <h2>Plan Builder</h2>
              <p>Create the plan, add days, then save.</p>
            </div>
          </div>

          <div class="builder-body">
            <div class="builder-topbar">
              <div class="stack-form single-field">
                <label>
                  Plan name
                  <input
                    data-focus-key="plan-name"
                    value="${escapeAttribute(state.builder.name)}"
                    oninput="app.updatePlanField('name', this.value)"
                    placeholder="Upper / Lower Split"
                  />
                </label>
              </div>
              <button class="button secondary" onclick="app.addDay()">Add day</button>
            </div>

            <div class="plan-days">
              ${state.builder.days.map(renderDayBuilder).join("")}
            </div>

            <div class="builder-footer">
              <p class="helper">Save when the days and exercises look right.</p>
              <button class="button primary" onclick="app.savePlan()" ${state.saving ? "disabled" : ""}>
                ${state.saving ? "Saving..." : "Save plan"}
              </button>
            </div>
          </div>
        </section>
      </main>

      <section class="panel">
        <div class="section-header">
          <div>
            <h2>Saved Plans</h2>
            <p>Start a day directly from here when you are ready to train.</p>
          </div>
        </div>
        <div class="plans-list">
          ${state.plans.length ? state.plans.map(renderPlanCard).join("") : renderPlansEmptyState()}
        </div>
      </section>

      <section class="panel">
        <div class="section-header">
          <div>
            <h2>Exercise Library</h2>
            <p>Grouped by primary body part.</p>
          </div>
        </div>
        <div class="exercise-groups">
          ${renderExerciseGroups()}
        </div>
      </section>
    </div>
  `;
  restoreViewState(snapshot);
}

function renderDayBuilder(day, index) {
  const label = day.name.trim() || `Day ${index + 1}`;
  const exerciseCount = day.blocks.reduce((sum, block) => sum + block.exercises.length, 0);

  return `
    <article class="day-section ${day.expanded ? "is-open" : ""}">
      <button class="day-toggle" onclick="app.toggleDay('${day.id}')">
        <div class="day-toggle-main">
          <span class="chevron">${day.expanded ? "▼" : "▶"}</span>
          <div>
            <strong>${escapeHtml(label)}</strong>
            <div class="muted">${exerciseCount} exercise${exerciseCount === 1 ? "" : "s"}</div>
          </div>
        </div>
        <span class="day-index">Day ${index + 1}</span>
      </button>

      ${day.expanded
        ? `
          <div class="day-body">
            <div class="day-header-row">
              <div class="day-title-row">
                ${
                  day.editing
                    ? `
                      <div class="day-title-edit">
                        <input
                          class="day-title-input"
                          data-focus-key="day-name-${day.id}"
                          value="${escapeAttribute(day.name)}"
                          oninput="app.updateDayName('${day.id}', this.value)"
                          onkeydown="if(event.key==='Enter'){app.stopDayEditing('${day.id}')}"
                          placeholder="Push day"
                        />
                        <button class="icon-button" onclick="app.stopDayEditing('${day.id}')" aria-label="Save day name" title="Save day name">
                          ${icon("check")}
                        </button>
                      </div>
                    `
                    : `
                      <strong class="day-title-text">${escapeHtml(label)}</strong>
                    `
                }
                <button class="icon-button" onclick="app.startDayEditing('${day.id}')" aria-label="Edit day name" title="Edit day name">
                  ${icon("pencil")}
                </button>
              </div>
              <div class="day-actions">
                <button class="icon-text-button" onclick="app.addBlock('${day.id}', 'normal')" aria-label="Add exercise" title="Add exercise">
                  ${icon("plus")}
                  <span>Exercise</span>
                </button>
                <button class="icon-text-button" onclick="app.addBlock('${day.id}', 'superset')" aria-label="Add superset" title="Add superset">
                  ${icon("layers")}
                  <span>Superset</span>
                </button>
                <button class="icon-button danger" onclick="app.removeDay('${day.id}')" aria-label="Remove day" title="Remove day">
                  ${icon("trash")}
                </button>
              </div>
            </div>
            <div class="block-list">
              ${day.blocks.map((block) => renderBlockBuilder(day.id, block)).join("")}
            </div>
          </div>
        `
        : ""}
    </article>
  `;
}

function renderBlockBuilder(dayId, block) {
  return `
    <div class="builder-block">
      <div class="builder-block-head">
        <div>
          <strong>${block.type === "superset" ? "Superset" : "Exercise"}</strong>
          <div class="muted">${block.type === "superset" ? "Two movements back to back." : ""}</div>
        </div>
        <div class="row-actions">
          <button class="icon-button danger" onclick="app.removeBlock('${dayId}', '${block.id}')" aria-label="Remove exercise block" title="Remove exercise block">
            ${icon("trash")}
          </button>
        </div>
      </div>
      <div class="slot-list">
        ${block.exercises
          .map((slot, slotIndex) => renderExerciseSlot(dayId, block.id, slot, slotIndex))
          .join("")}
      </div>
    </div>
  `;
}

function renderExerciseSlot(dayId, blockId, slot, slotIndex) {
  const suggestions =
    slot.exerciseId && slot.query === getExerciseName(slot.exerciseId) ? [] : matchingExercises(slot.query);

  return `
    <div class="exercise-picker">
      <div class="exercise-row">
        <label class="exercise-field">
          <span>${blockLabel(blockId, slotIndex)}</span>
          <input
            data-focus-key="exercise-query-${dayId}-${blockId}-${slotIndex}"
            value="${escapeAttribute(slot.query)}"
            oninput="app.updateExerciseQuery('${dayId}', '${blockId}', ${slotIndex}, this.value)"
            placeholder="Search exercise"
          />
        </label>
        <label class="stepper-field">
          <span>Sets</span>
          <div class="stepper">
            <button class="stepper-btn" onclick="app.stepBlockField('${dayId}', '${blockId}', ${slotIndex}, 'sets', -1)" aria-label="Decrease sets">−</button>
            <input
              data-focus-key="exercise-sets-${dayId}-${blockId}-${slotIndex}"
              type="number"
              min="1"
              max="20"
              value="${escapeAttribute(String(slot.sets))}"
              oninput="app.updateBlockField('${dayId}', '${blockId}', ${slotIndex}, 'sets', this.value)"
            />
            <button class="stepper-btn" onclick="app.stepBlockField('${dayId}', '${blockId}', ${slotIndex}, 'sets', 1)" aria-label="Increase sets">+</button>
          </div>
        </label>
        <label class="stepper-field">
          <span>Reps</span>
          <div class="stepper">
            <button class="stepper-btn" onclick="app.stepBlockField('${dayId}', '${blockId}', ${slotIndex}, 'reps', -1)" aria-label="Decrease reps">−</button>
            <input
              data-focus-key="exercise-reps-${dayId}-${blockId}-${slotIndex}"
              type="number"
              min="1"
              value="${escapeAttribute(String(slot.reps))}"
              oninput="app.updateBlockField('${dayId}', '${blockId}', ${slotIndex}, 'reps', this.value)"
            />
            <button class="stepper-btn" onclick="app.stepBlockField('${dayId}', '${blockId}', ${slotIndex}, 'reps', 1)" aria-label="Increase reps">+</button>
          </div>
        </label>
        <div class="slot-state ${slot.exerciseId ? "is-complete" : ""}">${slot.exerciseId ? "Ready" : "Pick"}</div>
      </div>
      ${suggestions.length
        ? `
          <div class="exercise-results">
            ${renderExerciseSuggestions(dayId, blockId, slotIndex, suggestions)}
          </div>
        `
        : ""}
    </div>
  `;
}

function renderSession(progress) {
  const session = state.activeSession;
  if (!session) return "";

  const allSets = session.blocks.flatMap((block) => block.exercises.flatMap((exercise) => exercise.sets));
  const completed = allSets.filter((set) => set.completed).length;

  return `
    <div class="session-shell">
      <div class="session-header">
        <div>
          <h2>Active Workout</h2>
          <p>${escapeHtml(session.plan_name)} · ${escapeHtml(session.day_name)}</p>
        </div>
        ${session.status === "active" ? `<button class="button primary" onclick="app.completeSession(${session.id})">Complete</button>` : ""}
      </div>

      <div class="session-hero">
        <div class="session-meta">
          <span class="tag">${escapeHtml(session.status)}</span>
          <strong>${completed} / ${allSets.length} sets</strong>
        </div>
        <div class="progress-bar"><div class="progress-fill" style="width:${progress}%"></div></div>
      </div>

      <div class="session-blocks">
        ${session.blocks
          .map(
            (block) => `
              <section class="session-block">
                <div class="session-block-head">
                  <strong>${block.type === "superset" ? "Superset" : "Exercise block"} ${block.block_order}</strong>
                  <span class="muted">${block.type === "superset" ? "Alternate both movements" : "Finish all sets before moving on"}</span>
                </div>
                ${block.exercises.map((exercise) => renderSessionExercise(session.id, exercise)).join("")}
              </section>
            `,
          )
          .join("")}
      </div>
    </div>
  `;
}

function renderSessionExercise(sessionId, exercise) {
  return `
    <div class="session-exercise">
      <div class="session-exercise-head">
        <strong>${escapeHtml(exercise.exercise_name)}</strong>
        <span class="muted">${exercise.sets.length} sets</span>
      </div>
      <div class="set-stack">
        ${exercise.sets
          .map(
            (set) => `
              <div class="set-row">
                <input
                  class="checkbox"
                  id="set-complete-${set.id}"
                  type="checkbox"
                  ${set.completed ? "checked" : ""}
                  onchange="app.updateSessionSet(${sessionId}, ${set.id})"
                />
                <div class="set-info">
                  <strong>Set ${set.set_order}</strong>
                  <span class="muted">Target ${escapeHtml(set.target_reps)}</span>
                </div>
                <label>
                  <span>Weight</span>
                  <input
                    data-focus-key="session-weight-${set.id}"
                    id="set-weight-${set.id}"
                    type="number"
                    step="0.5"
                    value="${set.weight_kg ?? ""}"
                    onchange="app.updateSessionSet(${sessionId}, ${set.id})"
                  />
                </label>
                <label>
                  <span>Reps</span>
                  <input
                    data-focus-key="session-reps-${set.id}"
                    id="set-reps-${set.id}"
                    type="number"
                    min="0"
                    value="${set.reps_done ?? ""}"
                    onchange="app.updateSessionSet(${sessionId}, ${set.id})"
                  />
                </label>
                <span class="slot-state ${set.completed ? "is-complete" : ""}">${set.completed ? "Done" : "Open"}</span>
              </div>
            `,
          )
          .join("")}
      </div>
    </div>
  `;
}

function renderPlanCard(plan) {
  return `
    <article class="plan-card">
      <header>
        <div>
          <h3>${escapeHtml(plan.name)}</h3>
          <p class="plan-note">${escapeHtml(plan.notes || "No notes")}</p>
        </div>
        <div class="row-actions">
          <span class="pill">${plan.days.length} day${plan.days.length === 1 ? "" : "s"}</span>
          <button class="danger-button" onclick="app.deletePlan(${plan.id})">Delete</button>
        </div>
      </header>
      <div class="saved-days">
        ${plan.days
          .map(
            (day) => `
              <div class="saved-day">
                <div class="saved-day-head">
                  <div>
                    <strong>${escapeHtml(day.name)}</strong>
                    <div class="muted">${day.blocks.length} block${day.blocks.length === 1 ? "" : "s"}</div>
                  </div>
                  <button class="button secondary" onclick="app.startWorkout(${plan.id}, ${day.id})">Start</button>
                </div>
                <div class="summary-list">
                  ${day.blocks
                    .map(
                      (block) => `
                        <div class="summary-line">
                          <div class="summary-main">
                            <strong>${block.type === "superset" ? "Superset" : "Exercise"}</strong>
                            <span class="muted">${block.exercises.map((exercise) => escapeHtml(exercise.exercise_name)).join(" + ")}</span>
                          </div>
                          <span class="muted">${block.exercises.map((exercise) => `${exercise.sets} × ${escapeHtml(exercise.reps)}`).join(" · ")}</span>
                        </div>
                      `,
                    )
                    .join("")}
                </div>
              </div>
            `,
          )
          .join("")}
      </div>
    </article>
  `;
}

function renderPlansEmptyState() {
  return `
    <div class="empty-state compact empty-inline">
      <h3>No saved plans yet</h3>
      <p>Create your first template and it will appear here.</p>
      <button class="button primary" onclick="app.focusBuilder()">Create plan</button>
    </div>
  `;
}

function renderExerciseSuggestions(dayId, blockId, slotIndex, suggestions) {
  const grouped = groupExercisesByBodyPart(suggestions);
  return Object.entries(grouped)
    .map(
      ([group, exercises]) => `
        <div class="suggestion-group">
          <div class="suggestion-group-title">${escapeHtml(group)}</div>
          ${exercises
            .map(
              (exercise) => `
                <button class="result-button" onclick="app.selectExercise('${dayId}', '${blockId}', ${slotIndex}, '${exercise.id}')">
                  <strong>${escapeHtml(exercise.name)}</strong>
                  <span>${escapeHtml(exercise.primary_muscles.join(", "))} · ${escapeHtml(exercise.category)}</span>
                </button>
              `,
            )
            .join("")}
        </div>
      `,
    )
    .join("");
}

function renderExerciseGroups() {
  const grouped = groupExercisesByBodyPart(state.exercises);
  return Object.entries(grouped)
    .sort(([a], [b]) => a.localeCompare(b))
    .map(
      ([group, exercises]) => `
        <details class="exercise-group">
          <summary>
            <strong>${escapeHtml(group)}</strong>
            <span class="muted">${exercises.length} exercises</span>
          </summary>
          <div class="exercise-group-list">
            ${exercises
              .slice(0, 24)
              .map(
                (exercise) => `
                  <div class="exercise-group-item">
                    ${exercise.image_url ? `<img class="exercise-group-image" src="${escapeAttribute(exercise.image_url)}" alt="${escapeAttribute(exercise.name)}" loading="lazy" />` : `<div class="exercise-group-image placeholder"></div>`}
                    <div class="exercise-group-copy">
                      <strong>${escapeHtml(exercise.name)}</strong>
                      <span>${escapeHtml(exercise.short_description || exercise.primary_muscles.join(", "))}</span>
                    </div>
                  </div>
                `,
              )
              .join("")}
          </div>
        </details>
      `,
    )
    .join("");
}

function flash(message) {
  state.notice = message;
  render();
  window.clearTimeout(flash.timer);
  flash.timer = window.setTimeout(() => {
    state.notice = "";
    render();
  }, 2800);
}

async function fetchJson(url, options = {}, allowEmpty = false) {
  const response = await fetch(url, options);
  if (allowEmpty && response.status === 204) {
    return null;
  }
  const data = await response.json();
  if (!response.ok) {
    throw new Error(data.error || "Request failed");
  }
  return data;
}

function escapeHtml(value) {
  return String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function escapeAttribute(value) {
  return escapeHtml(value ?? "");
}

function blockLabel(_blockId, slotIndex) {
  return slotIndex === 0 ? "Exercise" : "Exercise 2";
}

function groupExercisesByBodyPart(exercises) {
  return exercises.reduce((groups, exercise) => {
    const key = exercise.primary_muscles?.[0]
      ? titleCase(exercise.primary_muscles[0])
      : "Other";
    if (!groups[key]) groups[key] = [];
    groups[key].push(exercise);
    return groups;
  }, {});
}

function titleCase(value) {
  return String(value)
    .split(" ")
    .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
    .join(" ");
}

function icon(name) {
  const icons = {
    trash: `
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="M9 3h6l1 2h4v2H4V5h4l1-2Zm1 7h2v7h-2v-7Zm4 0h2v7h-2v-7ZM7 10h2v7H7v-7Zm-1 10h12l1-12H5l1 12Z"/>
      </svg>
    `,
    pencil: `
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="m16.9 3.5 3.6 3.6-11 11L6 18l-.1-3.5 11-11ZM5 20h14v2H5z"/>
      </svg>
    `,
    plus: `
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="M11 5h2v6h6v2h-6v6h-2v-6H5v-2h6z"/>
      </svg>
    `,
    layers: `
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="m12 4 8 4-8 4-8-4 8-4Zm-8 8 8 4 8-4v4l-8 4-8-4v-4Z"/>
      </svg>
    `,
    check: `
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <path d="m9.2 16.6-4.3-4.3 1.4-1.4 2.9 2.9 8.5-8.5 1.4 1.4-9.9 9.9Z"/>
      </svg>
    `,
  };

  return icons[name] || "";
}

function captureViewState() {
  const active = document.activeElement;
  const isEditable =
    active &&
    (active.tagName === "INPUT" || active.tagName === "TEXTAREA" || active.isContentEditable);

  return {
    token: ++renderToken,
    scrollX: window.scrollX,
    scrollY: window.scrollY,
    focusKey: isEditable ? active.dataset.focusKey || null : null,
    selectionStart: isEditable && typeof active.selectionStart === "number" ? active.selectionStart : null,
    selectionEnd: isEditable && typeof active.selectionEnd === "number" ? active.selectionEnd : null,
  };
}

function restoreViewState(snapshot) {
  if (!snapshot || snapshot.token !== renderToken) return;

  window.scrollTo(snapshot.scrollX, snapshot.scrollY);

  if (!snapshot.focusKey) return;

  const next = document.querySelector(`[data-focus-key="${snapshot.focusKey}"]`);
  if (!next) return;

  next.focus({ preventScroll: true });

  if (
    typeof snapshot.selectionStart === "number" &&
    typeof snapshot.selectionEnd === "number" &&
    typeof next.setSelectionRange === "function"
  ) {
    next.setSelectionRange(snapshot.selectionStart, snapshot.selectionEnd);
  }
}
