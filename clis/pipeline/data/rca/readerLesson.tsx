import { createRoot } from 'react-dom/client';
import { parseStream } from 'reader/domain/problems';
import { cues, formulaKey, notation, statement } from 'reader/domain/presentation';
import { AnswerCue, DesignAnswer, Examples, MathBlock } from 'reader/ui/Examples';

function Lesson({ lesson }) {
  const { formula, exampleFormula, examples, walkthrough, choices, guide, takeaway, cost } = lesson;
  const cue = formula?.cue || lesson.answer;
  return <>
    <DesignAnswer text={cue} />
    {formula && <MathBlock equation={formula} symbols={formulaKey(formula.expression,lesson.symbols)} />}
    {formula?.after && <DesignAnswer text={formula.after} />}
    {(examples.length>0 || choices || exampleFormula || lesson.diagram) && <h4>Example</h4>}
    {choices || lesson.diagram
      ? <AnswerCue lesson={lesson} inset={0} />
      : exampleFormula
        ? <MathBlock equation={exampleFormula} />
        : examples.length>0 && <Examples lines={examples} inset={0} walkthrough={walkthrough} design={cost.startsWith('Design trade-off:')} />}
    {guide && <p>{guide.description}</p>}
    {takeaway && takeaway!==cue && <><h4>Takeaway</h4><div>{takeaway}</div></>}
    {walkthrough.length>0 && <><h4>Walkthrough</h4>{walkthrough.map((step,i)=><div key={i}>{step}</div>)}</>}
    {cost && <><h4>Cost</h4><div>{cost}</div></>}
  </>;
}

class ReaderLesson extends HTMLElement {
  connectedCallback() {
    this.root=createRoot(this);
    this.root.render(<Lesson lesson={this.lesson} />);
  }
  disconnectedCallback() {this.root?.unmount()}
}
customElements.define('reader-lesson',ReaderLesson);

window.readerPreview=(sections)=>{
  const text=['Question','Answer','Code','Cost','Example','Takeaway','Walkthrough']
    .filter(key=>sections[key]).map(key=>'## '+key+'\n'+sections[key].trim()).join('\n');
  const {question,explanation}=parseStream(text);
  if(!explanation)return;
  const panel=document.createElement('reader-lesson');
  panel.lesson=explanation;
  const bullets=cues(question);
  return {panel,bullets,full:notation(statement(question))};
};
