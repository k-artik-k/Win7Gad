const monthEl = document.getElementById("month");
const dayEl = document.getElementById("day");
const yearEl = document.getElementById("year");

let currentDay = null;

function renderDate() {
  const now = new Date();

  monthEl.innerText =
    now.toLocaleString("default", { month: "long" });

  yearEl.innerText = now.getFullYear();

  if (currentDay !== now.getDate()) {

    dayEl.classList.add("flip-out");

    setTimeout(() => {
      dayEl.innerText = now.getDate();
      dayEl.classList.remove("flip-out");
      dayEl.classList.add("flip-in");

      setTimeout(() => {
        dayEl.classList.remove("flip-in");
      }, 400);

    }, 200);

    currentDay = now.getDate();
  }
}

/* Check every minute */
setInterval(renderDate, 60000);

renderDate();
