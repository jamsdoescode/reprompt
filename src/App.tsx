import { useState } from "react";
import { ImportScreen } from "./components/ImportScreen";
import { Editor } from "./components/Editor";
import { Screen, TimelineProject } from "./types";
import "./App.css";

function App() {
  const [screen, setScreen] = useState<Screen>("import");
  const [project, setProject] = useState<TimelineProject | null>(null);

  if (screen === "editor" && project) {
    return (
      <Editor
        initialProject={project}
        onBack={() => {
          setScreen("import");
          setProject(null);
        }}
      />
    );
  }

  return (
    <ImportScreen
      onProjectReady={(p) => {
        setProject(p);
        setScreen("editor");
      }}
    />
  );
}

export default App;
