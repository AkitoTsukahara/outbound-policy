//! One bounded exchange with an explicitly trusted recursive TCP resolver.
//! No search suffixes, cache, retries, or fallback to the OS resolver.
use hickory_proto::{
    op::{Message, MessageType, OpCode, Query, ResponseCode},
    rr::{DNSClass, Name, RData, RecordType},
};
use outbound_policy_guard::Answer;
use std::net::SocketAddr;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{Instant, timeout_at},
};

pub(super) async fn resolve(server: SocketAddr, name: String, deadline: Instant) -> Answer {
    timeout_at(deadline, lookup(server, &name))
        .await
        .ok()
        .flatten()
        .unwrap_or(Answer::Incomplete)
}

async fn lookup(server: SocketAddr, name: &str) -> Option<Answer> {
    let name = Name::from_ascii(name).ok()?;
    let mut stream = TcpStream::connect(server).await.ok()?;
    let mut a = vec![];
    let mut aaaa = vec![];
    let mut chain = None;
    for ty in [RecordType::A, RecordType::AAAA] {
        let mut query = Message::query();
        query.metadata.recursion_desired = true;
        query.add_query(Query::query(name.clone(), ty));
        let packet = query.to_vec().ok()?;
        stream.write_u16(packet.len().try_into().ok()?).await.ok()?;
        stream.write_all(&packet).await.ok()?;
        let mut buf = vec![0; stream.read_u16().await.ok()? as usize];
        stream.read_exact(&mut buf).await.ok()?;
        let response = Message::from_vec(&buf).ok()?;
        let path = validate(&query, &response)?;
        if chain.as_ref().is_some_and(|previous| previous != &path) {
            return None;
        }
        chain = Some(path);
        for record in response.answers {
            match record.data {
                RData::A(v) => a.push(v.0),
                RData::AAAA(v) => aaaa.push(v.0),
                _ => {}
            }
        }
    }
    Some(Answer::Complete { a, aaaa })
}

// Require one continuous CNAME chain ending in the complete requested RRset
// or an SOA-backed NODATA response. Do not follow additional names locally.
fn validate(query: &Message, response: &Message) -> Option<Vec<Name>> {
    let h = &response.metadata;
    if h.id != query.metadata.id
        || h.message_type != MessageType::Response
        || h.op_code != OpCode::Query
        || h.truncation
        || h.response_code != ResponseCode::NoError
        || response.queries != query.queries
    {
        return None;
    }
    let question = &query.queries[0];
    let mut path = vec![question.name().clone()];
    let mut addresses = 0;
    for record in &response.answers {
        if record.dns_class != DNSClass::IN || &record.name != path.last()? {
            return None;
        }
        match &record.data {
            RData::CNAME(target)
                if addresses == 0 && path.len() <= 16 && !path.contains(&target.0) =>
            {
                path.push(target.0.clone())
            }
            RData::A(_) if question.query_type() == RecordType::A => addresses += 1,
            RData::AAAA(_) if question.query_type() == RecordType::AAAA => addresses += 1,
            _ => return None,
        }
    }
    let terminal = path.last()?;
    if addresses == 0
        && !response.authorities.iter().any(|r| {
            r.dns_class == DNSClass::IN
                && matches!(r.data, RData::SOA(_))
                && r.name.zone_of(terminal)
        })
    {
        return None;
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hickory_proto::rr::{
        Record,
        rdata::{A, CNAME},
    };

    #[test]
    fn reject_incomplete_mismatched_or_ambiguous_answers() {
        let name = Name::from_ascii("api.example.").unwrap();
        let mut q = Message::query();
        q.add_query(Query::query(name.clone(), RecordType::A));
        let mut r = q.clone().into_response();
        assert!(validate(&q, &r).is_none()); // empty without SOA
        r.add_answer(Record::from_rdata(
            name.clone(),
            5,
            RData::A(A::new(192, 0, 2, 1)),
        ));
        assert!(validate(&q, &r).is_some());
        r.metadata.truncation = true;
        assert!(validate(&q, &r).is_none());
        r.metadata.truncation = false;
        r.metadata.id ^= 1;
        assert!(validate(&q, &r).is_none());
        r.metadata.id ^= 1;
        r.add_answer(Record::from_rdata(
            name.clone(),
            5,
            RData::CNAME(CNAME(name)),
        ));
        assert!(validate(&q, &r).is_none());
        r.answers.remove(0);
        assert!(validate(&q, &r).is_none());
    }
}
